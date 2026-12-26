"""Exercise the console script and the registered adapter without a CLI dependency."""

from __future__ import annotations

import json
import os
import shutil
import subprocess
import sys
import time
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch

from anarchitecture_dbt_governance import native
from anarchitecture_dbt_governance.exit_codes import exit_code_for_diagnostics

PACKAGE = Path(__file__).resolve().parents[1]
FIXTURES = PACKAGE.parent / "dbt/tests/fixtures"
BIN = PACKAGE.parents[2] / "target/debug"
SUFFIX = ".exe" if os.name == "nt" else ""
HOST = Path(sys.executable).parent / ("dbt-governance" + SUFFIX)


class NativeHostTests(unittest.TestCase):
    def setUp(self):
        scratch = TemporaryDirectory(prefix="dbt project ")
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)
        self.env = {
            **os.environ,
            "AGOV_BIN": str(self.root / "absent"),
            "AGOV_ADAPTER_DBT": str(BIN / ("agov-adapter-dbt" + SUFFIX)),
            "PATH": str(self.root / "no-programs"),
        }
        self.env.pop("DBT_GOVERNANCE_RUNTIME", None)
        self.env.pop("PYTHONPATH", None)
        (self.root / "target").mkdir()
        self.manifest = self.root / "target/manifest.json"
        self.config = self.root / "governance.yml"
        self.project("simple-project")

    def project(self, name):
        fixture = FIXTURES / name
        shutil.copy(fixture / "dbt_project.yml", self.root)
        shutil.copy(fixture / "manifest.json", self.manifest)

    def cli(self, code, *args):
        process = subprocess.run(
            [HOST, *args],
            env=self.env,
            cwd=self.root,
            capture_output=True,
            text=True,
            check=False,
            timeout=45,
        )
        self.assertEqual(process.stderr, "")
        self.assertEqual(process.returncode, code, process.stdout[:700])
        return process.stdout

    def check(self, code, *args):
        data = json.loads(self.cli(code, "check", "--json", *args))
        self.assertEqual(data["host"]["exitCode"], code)
        return data

    def test_native_reports_without_agov_or_node(self):
        for name, code, score in (
            ("simple-project", 0, 62),
            ("metadata-rich", 0, 76),
            ("layered-project", 1, 45),
            ("unresolved-dependency", 0, 62),
        ):
            with self.subTest(name=name):
                self.project(name)
                report = self.check(code, "--parse", "--report-path", "report.json")
                self.assertEqual(
                    json.loads((self.root / "report.json").read_text()), report
                )
                self.assertEqual(report["runtime"]["contractVersion"], "1.0.0")
                self.assertFalse(report["artifacts"]["invokedParse"])
                result = report["result"]
                self.assertTrue(result["ok"])
                self.assertEqual(report["runtime"]["packageName"], native.PACKAGE)
                self.assertEqual(result["assessment"]["health"]["score"], score)
                self.assertEqual(result["workspace"], result["assessment"]["workspace"])

    def test_invocation_metadata_survives_success_and_failed_extraction(self):
        success = self.check(0)
        self.manifest.write_text("{bad")
        failure = self.check(2)
        for report in (success, failure):
            runtime = report["runtime"]
            self.assertEqual(runtime, report["result"]["metadata"]["runtime"])
            self.assertEqual(runtime["packageName"], native.PACKAGE)
            self.assertEqual(
                runtime["metadata"]["hostPackage"], report["host"]["package"]
            )
            self.assertEqual(
                runtime["metadata"]["hostVersion"], report["host"]["version"]
            )
            self.assertEqual(runtime["workingDirectory"], str(self.root.resolve()))
            self.assertTrue(runtime["generatedAt"].endswith("Z"))
            self.assertTrue(runtime["requestId"])
            self.assertEqual(runtime["requestId"], runtime["invocationId"])
        self.assertNotEqual(
            success["runtime"]["requestId"], failure["runtime"]["requestId"]
        )
        self.assertEqual(
            success["result"]["assessment"]["metadata"]["runtime"], success["runtime"]
        )

    def test_policy_override_keeps_findings_and_never_masks_errors(self):
        self.project("layered-project")
        self.config.write_text("host:\n  ci:\n    failOnBlockingViolations: false\n")
        report = self.check(0)
        self.assertTrue(
            any(v["severity"] == "error" for v in report["result"]["violations"])
        )
        self.manifest.write_text("{bad")
        failure = self.check(2)["result"]
        self.assertFalse(failure["ok"])
        self.assertEqual(failure["error"]["code"], "governance.runtime.adapter_failed")
        self.assertEqual(
            failure["diagnostics"][0]["code"],
            "governance.dbt_adapter.malformed_manifest_json",
        )
        self.manifest.unlink()
        self.assertIn("missing_manifest", self.check(2)["diagnostics"][0]["code"])

    def test_profile_overlay_paths_and_rendering(self):
        self.manifest.rename(self.root / "artifacts.json")
        (self.root / "policy.yaml").write_text("name: source\nlayers: [stage, marts]\n")
        self.config.write_text(
            "profile:\n  path: policy.yaml\n  document: {name: overlay}\n"
            "adapter:\n  paths: {manifestPath: artifacts.json}\n"
            "  options: {validationMode: lenient}\n"
            "extension:\n  options: {createdAt: '2026-01-01T00:00:00Z'}\n"
        )
        (self.root / "agov.config.json").write_text("invalid project config")
        report = json.loads(self.cli(0, "report", "--format", "json"))
        self.assertEqual(report["result"]["assessment"]["profile"], "overlay")
        self.assertEqual(
            report["result"]["signals"][0]["createdAt"], "2026-01-01T00:00:00.000Z"
        )
        self.assertIn("#", self.cli(0, "report", "--format", "markdown"))
        self.assertIn("Blocking violations: 0", self.cli(0, "check"))
        self.assertTrue(self.check(2, "--config", "missing.yml")["diagnostics"])
        self.assertTrue(self.check(2, "--report-path", "target")["diagnostics"])

    def test_native_setup_doctor_and_starter(self):
        for command in ("setup", "doctor"):
            self.assertIn("Native dbt integration verified", self.cli(0, command))
        self.cli(0, "init")
        self.check(0)
        self.manifest.unlink()
        self.assertIn("missing_manifest", self.check(2)["diagnostics"][0]["code"])
        self.assertFalse(self.manifest.exists())
        self.env["AGOV_ADAPTER_DBT"] = "relative"
        self.cli(2, "doctor")
        self.env.pop("AGOV_ADAPTER_DBT")
        self.cli(2, "setup")

    def test_binding_rejects_bad_replies(self):
        valid = self.check(0)["result"]
        for text in (
            "",
            "noise",
            "{}",
            "[]",
            "{}{}",
            '{"ok":true}',
            json.dumps({**valid, "error": {}}),
            json.dumps({**valid, "assessment": {}}),
        ):
            with self.subTest(text=text[:40]):
                self.assertFalse(native._decode(text, {}).supported)
        for key in ("version", "adapter", "protocol", "contractVersion", "packageName"):
            with patch.dict(
                valid["runtime"], {key: "" if key == "version" else "wrong"}
            ):
                result = native._decode(json.dumps(valid), {})
                self.assertFalse(result.supported)
                self.assertEqual(exit_code_for_diagnostics(result.diagnostics), 3)

    @unittest.skipIf(os.name == "nt", "POSIX executable fixture")
    def test_incompatible_adapter_is_exit_three(self):
        worker = self.root / "wrong adapter"
        worker.write_text("#!/bin/sh\nIFS= read -r request\necho '{}'\n")
        worker.chmod(0o700)
        self.env["AGOV_ADAPTER_DBT"] = str(worker)
        self.cli(3, "doctor")
        self.assertIn("incompatible_runtime", self.check(3)["diagnostics"][0]["code"])

    @unittest.skipIf(os.name == "nt", "POSIX signal handling")
    def test_cancel_reaps_worker_and_fails_the_check(self):
        worker = self.root / "stalled"
        pid = worker.with_suffix(".pid")
        worker.write_text('#!/bin/sh\necho $$ > "$0.pid"\nexec /bin/sleep 20\n')
        worker.chmod(0o700)
        self.env["AGOV_ADAPTER_DBT"] = str(worker)
        with subprocess.Popen(
            [HOST, "check", "--json"],
            cwd=self.root,
            env=self.env,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
        ) as process:
            try:
                for _ in range(250):
                    if pid.is_file() and pid.stat().st_size:
                        break
                    time.sleep(0.02)
                process.terminate()
                stdout, stderr = process.communicate(timeout=5)
            finally:
                if process.poll() is None:
                    process.kill()
        self.assertEqual(process.returncode, 2, stderr)
        report = json.loads(stdout)
        self.assertIn("cancelled", report["diagnostics"][0]["message"])
        with self.assertRaises(ProcessLookupError):
            os.kill(int(pid.read_text()), 0)
