"""Offline selector, evidence and blocker regression tests."""

import contextlib
import io
import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import baseline as rvb
import proofs
import rvb as cli
import watch


class Selection(unittest.TestCase):
    def test_scoped_union_is_stable(self):
        for events in (["schema", "node-lts", "schema"], ["node-lts", "protocol"]):
            self.assertEqual(rvb.select(events), ["blocker", "native", "node", "wheel"])
        self.assertEqual(rvb.select(["registry", "security"], "npm"), ["node"])
        self.assertEqual(rvb.select(["release"], "dbt"), ["native", "wheel"])
        self.assertEqual(rvb.select(["native-first"]), ["blocker"])
        self.assertEqual(rvb.select(["lock"], "python"), ["wheel"])

    def test_known_paths_and_unknown_impact(self):
        self.assertEqual(rvb.select([], paths=["packages/governance/host-dbt/uv.lock"]), ["wheel"])
        self.assertEqual(rvb.select([], paths=["yarn.lock", "nx.json"]), ["blocker", "node"])
        for request in [
            rvb.select([]),
            rvb.select(["unknown"], "npm"),
            rvb.select(["protocol"], "nx"),
            rvb.select([], paths=["new-sdk"]),
        ]:
            self.assertEqual(request, sorted(rvb.ALL))
        self.assertEqual(set(rvb.matrix()), rvb.ALL)

    def test_plan_is_never_proof_and_does_not_replace_receipts(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / "result.json"
            cmd = [sys.executable, rvb.HERE / "rvb.py", "plan", "--event", "schema", "--output", str(out)]
            subprocess.run(cmd, check=True)
            data = rvb.read(out)
            self.assertEqual(data["selection"], ["native", "wheel"])
            self.assertEqual([r["status"] for r in data["results"]], ["not-run", "not-run"])
            self.assertEqual(len(data["proofDigest"]), 64)
            self.assertNotEqual(subprocess.run(cmd, capture_output=True).returncode, 0)
            self.assertEqual(data, rvb.read(out))


class DailyWatch(unittest.TestCase):
    def setUp(self):
        self.npm = dict(
            name=rvb.BLOCKER["dependency"],
            version=rvb.DEV["devDependencies"][rvb.BLOCKER["dependency"]],
            dist={"integrity": "sha512-" + "A" * 86 + "=="},
        )
        self.node = [dict(version="v" + rvb.PIN, lts="Pinned"), dict(version="v99.0.0", lts=False)]
        self.rust = f'[pkg.rust]\nversion = "{rvb.RUST} (test)"'

    def observe(self):
        with patch.object(
            watch, "fetch", side_effect=[json.dumps(self.npm), json.dumps(self.node), self.rust]
        ):
            return watch.watch()

    def test_only_differences_select_proofs(self):
        current = self.observe()
        self.assertTrue(all(r["status"] == "current" and not r["proofs"] for r in current["observations"]))
        self.node.extend([dict(version="v28.1.0", lts="New"), dict(version="v28.10.0", lts="New")])
        self.npm["version"] = "0.1.0"
        self.rust = '[pkg.rust]\nversion = "1.200.0"'
        npm, node, rust = self.observe()["observations"]
        self.assertEqual(npm["proofs"], ["blocker"])
        self.assertEqual(node["upstream"], [rvb.PIN, "28.10.0"])
        self.assertEqual(node["proofs"], ["blocker", "node"])
        self.assertEqual(rust["proofs"], ["compiler"])
        self.node.reverse()
        self.assertEqual(self.observe()["observations"], [npm, node, rust])

    def test_missing_and_untrusted_inputs_leave_partial_plan_and_fail_the_watch(self):
        self.npm["version"] = "0.1.0\n::error::untrusted"
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / "watch.json"
            summary = Path(tmp) / "summary"
            with (
                patch.object(watch, "fetch", side_effect=[json.dumps(self.npm), TimeoutError(), self.rust]),
                patch.object(
                    sys, "argv", ["rvb.py", "plan", "--event", "daily", "--watch", "--output", str(out)]
                ),
                patch.dict(os.environ, GITHUB_STEP_SUMMARY=str(summary)),
                patch.object(cli, "execute", side_effect=AssertionError("unexpected candidate")),
            ):
                self.assertEqual(cli.main(), 1)
            data = rvb.read(out)
            self.assertEqual(
                [r["status"] for r in data["watch"]["observations"]],
                ["inconclusive", "inconclusive", "current"],
            )
            self.assertEqual(data["selection"], ["blocker", "node"])
            self.assertTrue(all(r["status"] == "not-run" for r in data["results"]))
            self.assertNotIn("untrusted", summary.read_text() + out.read_text())
            self.assertIsNone(data["environment"]["cargo"])

    def test_wrong_package_old_feed_and_missing_pinned_line_are_inconclusive(self):
        self.npm["name"] = "other"
        self.node = []
        self.rust = '[pkg.rust]\nversion = "1.1.0"'
        self.assertTrue(all(r["status"] == "inconclusive" for r in self.observe()["observations"]))


class Evidence(unittest.TestCase):
    def test_no_pass_on_missing_runtime_timeout_unsupported_or_failure(self):
        def raises(exc):
            def task(_):
                raise exc

            return task

        for error, status in [
            (FileNotFoundError(), "inconclusive"),
            (subprocess.TimeoutExpired("cargo", 1), "inconclusive"),
            (rvb.Unsupported("abi"), "unsupported"),
            (rvb.Unavailable("yanked"), "inconclusive"),
            (ValueError("digest"), "failed"),
        ]:
            with contextlib.redirect_stderr(io.StringIO()):
                row = rvb.measure({"results": []}, "node", "candidate", raises(error))
            self.assertEqual(row["status"], status)

    def test_tampered_bundle_is_rejected_before_execution(self):
        with tempfile.TemporaryDirectory() as tmp:
            work = Path(tmp)
            (work / "bundle.json").write_text(
                json.dumps({"runtime": "rustc " + rvb.RUST, "artifacts": {"cli-1": {"sha256": "wrong"}}})
            )
            (work / "cli-1.crate").write_bytes(b"changed")
            with patch.object(proofs, "package", return_value={"name": "cli", "version": "1"}):
                with self.assertRaisesRegex(ValueError, "Stale bundle"):
                    proofs.verify_bundle({}, work)

    def test_unavailable_candidate_cannot_fall_back_to_path(self):
        with tempfile.TemporaryDirectory() as tmp:
            with self.assertRaises(rvb.Unavailable):
                proofs.compiler({"baseline": "candidate"}, Path(tmp), Path(tmp))

    def test_comparison_requires_both_controls_and_same_assertions(self):
        before = dict(status="passed", runtime="before", tests=5)
        after = dict(status="passed", runtime="after", tests=5)
        self.assertEqual(rvb.compare(before, after), "passed")
        self.assertEqual(rvb.compare(before, before), "inconclusive")
        self.assertEqual(rvb.compare(before, after | {"tests": 4}), "regression detected")
        self.assertEqual(rvb.compare(before, after | {"status": "inconclusive"}), "inconclusive")

    def test_synthetic_blocker_dispositions(self):
        before = dict(status="failed", runtime="old", reason=rvb.BLOCKER["failure"], graphInput="abc")
        candidate = dict(before, runtime="new")
        self.assertEqual(rvb.compare(before, candidate, True), "still failing")
        self.assertEqual(
            rvb.compare(before, dict(candidate, status="passed"), True), "resolved in tested scope"
        )
        for delta in [{"reason": "other failure"}, {"graphInput": "changed"}, {"status": "inconclusive"}]:
            self.assertEqual(rvb.compare(before, candidate | delta, True), "inconclusive")
        self.assertEqual(rvb.compare(dict(before, status="passed"), candidate, True), "inconclusive")
        self.assertEqual(
            rvb.compare(before, dict(candidate, singleBinding=False), True), "regression detected"
        )


if __name__ == "__main__":
    unittest.main()
