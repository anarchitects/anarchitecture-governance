"""Offline selector, evidence and blocker regression tests."""

import contextlib
import io
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from datetime import datetime, timezone
from pathlib import Path
from unittest.mock import patch

import baseline as rvb
import pilot
import planning
import proofs
import rvb as cli
import watch


class Selection(unittest.TestCase):
    def test_scoped_union_is_stable(self):
        for events in (["schema", "node-lts", "schema"], ["node-lts", "protocol"]):
            self.assertEqual(planning.select(events), ["blocker", "native", "node", "wheel"])
        self.assertEqual(planning.select(["registry", "security"], "npm"), ["node"])
        self.assertEqual(planning.select(["release"], "dbt"), ["native", "wheel"])
        self.assertEqual(planning.select(["native-first"]), ["blocker"])
        self.assertEqual(planning.select(["lock"], "python"), ["wheel"])

    def test_known_paths_and_unknown_impact(self):
        self.assertEqual(planning.select([], paths=["packages/governance/host-dbt/uv.lock"]), ["wheel"])
        self.assertEqual(planning.select([], paths=["yarn.lock", "nx.json"]), ["blocker", "node"])
        for request in [
            planning.select([]),
            planning.select(["unknown"], "npm"),
            planning.select(["protocol"], "nx"),
            planning.select([], paths=["new-sdk"]),
        ]:
            self.assertEqual(request, sorted(planning.ALL))
        self.assertEqual(set(planning.matrix()), planning.ALL)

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
            name=planning.BLOCKER["dependency"],
            version=rvb.DEV["devDependencies"][planning.BLOCKER["dependency"]],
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


class Pilot(unittest.TestCase):
    def setUp(self):
        self.instant = datetime(2027, 1, 2, tzinfo=timezone.utc)
        self.env = dict(
            GITHUB_REPOSITORY=pilot.REPO,
            GITHUB_REF="refs/heads/main",
            GITHUB_EVENT_NAME="schedule",
            GITHUB_RUN_ATTEMPT="1",
            RVB_NODE_PILOT=pilot.scope(),
        )
        self.node = dict(event="node-lts", upstream=[rvb.PIN, "26.15.1"], status="different")
        self.plan = dict(watch=dict(status="observed", observations=[self.node]))

    def test_scope_tracks_execution_inputs_and_ignores_nx_and_manual_proofs(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            packages = root / "packages/governance"
            for name in (
                *pilot.PILOT_FILES,
                "packages/governance/core/package.json",
                "packages/governance/cli-js/package.json",
            ):
                (root / name).parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(rvb.ROOT / name, root / name)
            with patch.object(pilot, "ROOT", root), patch.object(rvb, "PACKAGES", packages):
                approved = self.env["RVB_NODE_PILOT"]
                for filename in ("test_rvb.py", "proofs.py", "rvb.py", "planning.py"):
                    (root / "tools/parity/rvb" / filename).write_text("# manual tooling")
                for folder in ("core", "cli-js"):
                    path = packages / folder / "package.json"
                    data = rvb.read(path)
                    data["nx"] = {"targets": {"example": {}}}
                    path.write_text(json.dumps(data))
                    self.assertEqual(pilot.scope(), approved)
                    for key in ("name", "version"):
                        path.write_text(json.dumps(data | {key: "changed"}))
                        self.assertNotEqual(pilot.scope(), approved)
                    path.write_text(json.dumps(data))
                for filename in pilot.PILOT_FILES:
                    path = root / filename
                    original = path.read_bytes()
                    path.write_bytes(original + b"\n")
                    self.assertNotEqual(pilot.scope(), approved, filename)
                    path.write_bytes(original)

    def test_controller_imports_only_bound_local_modules(self):
        code = """
import sys, pathlib, pilot
root = pathlib.Path(pilot.__file__).parent
for module in tuple(sys.modules.values()):
    path = getattr(module,'__file__', None)
    if path and pathlib.Path(path).parent == root:
        assert str(pathlib.Path(path).relative_to(pilot.ROOT)) in pilot.PILOT_FILES, path
"""
        subprocess.run([sys.executable, "-c", code], cwd=rvb.HERE, check=True)

    def test_inactive_summary_never_selects_or_discloses_the_setting(self):
        for changes, text in [
            (dict(RVB_NODE_PILOT="old-value"), "Scope digest mismatch"),
            (dict(RVB_NODE_PILOT=""), "unset"),
            (dict(GITHUB_EVENT_NAME="workflow_dispatch"), "Manual watches"),
            (dict(GITHUB_RUN_ATTEMPT="2"), "Reruns"),
        ]:
            with tempfile.TemporaryDirectory() as tmp:
                summary = Path(tmp) / "summary"
                output = Path(tmp) / "output"
                with (
                    patch.dict(
                        os.environ,
                        self.env | changes,
                        GITHUB_STEP_SUMMARY=str(summary),
                        GITHUB_OUTPUT=str(output),
                    ),
                    patch.object(pilot, "now", return_value=self.instant),
                    patch.object(pilot, "attempts", side_effect=AssertionError("unexpected history request")),
                    contextlib.redirect_stdout(io.StringIO()),
                ):
                    pilot.select()
                message = summary.read_text()
                self.assertIn("Node pilot — inactive", message)
                self.assertIn(text, message)
                self.assertNotIn("old-value", message)
                self.assertFalse(output.exists())

    def test_summary_separates_selection_from_completed_proof(self):
        with tempfile.TemporaryDirectory() as tmp:
            summary = Path(tmp) / "summary"
            output = Path(tmp) / "output"
            with (
                patch.dict(
                    os.environ,
                    self.env,
                    GITHUB_STEP_SUMMARY=str(summary),
                    GITHUB_OUTPUT=str(output),
                    GITHUB_SHA="sha",
                ),
                patch.object(pilot, "now", return_value=self.instant),
                patch.object(pilot, "read", return_value=self.plan | dict(source="sha", dirty=False)),
                patch.object(pilot, "attempts", side_effect=[[], ["26.15.1"], ["26.15.1"] * pilot.LIMIT]),
                patch.object(pilot, "released", return_value=True),
                contextlib.redirect_stdout(io.StringIO()),
            ):
                pilot.select()
                pilot.select()
                pilot.select()
            self.assertEqual(output.read_text(), "version=26.15.1\n")
            self.assertIn("Node pilot — selected", summary.read_text())
            self.assertIn("Node pilot — skipped", summary.read_text())
            self.assertIn("budget", summary.read_text())

    def test_only_approved_scheduled_main_during_pilot(self):
        self.assertTrue(pilot.authorized(self.env, self.instant))
        for key in self.env:
            self.assertFalse(pilot.authorized(self.env | {key: "changed"}, self.instant))
        for day in ("2026-12-29", "2027-01-27"):
            self.assertFalse(pilot.authorized(self.env, datetime.fromisoformat(day)))
        with patch.object(pilot, "scope", return_value="changed"):
            self.assertFalse(pilot.authorized(self.env, self.instant))

    def test_first_observation_then_only_new_lts_with_budget(self):
        self.assertEqual(pilot.choose(self.plan, []), "26.15.1")
        self.assertIsNone(pilot.choose(self.plan, ["26.15.1"]))
        self.assertIsNone(pilot.choose(self.plan, ["26.15.2"]))
        self.node["upstream"][-1] = "26.16.0"
        self.assertEqual(pilot.choose(self.plan, ["26.15.1"]), "26.16.0")
        self.assertIsNone(pilot.choose(self.plan, [f"26.15.{n}" for n in range(1, 6)]))
        for v in ("26.15.0", "27.0.0"):
            self.node["upstream"][-1] = v
            self.assertIsNone(pilot.choose(self.plan, []))
        self.node["upstream"][-1] = "26.15.2"
        self.plan["watch"]["status"] = "inconclusive"
        self.assertIsNone(pilot.choose(self.plan, []))

    def test_age_and_newer_release_stop_stale_choice(self):
        entry = dict(version="v26.15.1", lts="Lithium", date="2027-01-01")
        with patch.object(pilot, "fetch", return_value=json.dumps([entry])):
            self.assertFalse(pilot.released("26.15.1", self.instant))
            with self.assertRaises(ValueError):
                pilot.released("26.15.2", self.instant)
        with patch.object(pilot, "fetch", return_value=json.dumps([entry | {"date": "2026-12-31"}])):
            self.assertTrue(pilot.released("26.15.1", self.instant))

    def test_run_history_deduplication_and_failure_stop(self):
        runs = dict(total_count=2, workflow_runs=[dict(id=2), dict(id=1, status="completed")])
        job = dict(name="Node pilot 26.15.1", conclusion="success")
        jobs = dict(total_count=2, jobs=[job, dict(name="Node pilot ", conclusion="skipped")])
        with patch.dict(os.environ, GITHUB_RUN_ID="2"):
            with patch.object(pilot, "api", side_effect=[runs, jobs]):
                self.assertEqual(pilot.attempts(), ["26.15.1"])
            job["conclusion"] = "failure"
            with patch.object(pilot, "api", side_effect=[runs, jobs]), self.assertRaises(ValueError):
                pilot.attempts()
            with (
                patch.object(pilot, "api", return_value=runs | {"total_count": 3}),
                self.assertRaises(ValueError),
            ):
                pilot.attempts()

    def test_failed_control_and_revocation_prevent_candidate(self):
        def stage(row, *_):
            row.update(runtimes={rvb.PIN: "control", "26.15.1": "candidate"}, lock="one")

        for control, authority in [(ValueError("test"), [True]), (None, [True, False]), (None, [True, True])]:
            doc = {"results": []}
            with (
                patch.object(pilot, "stage", side_effect=stage),
                patch.object(pilot, "authorized", side_effect=authority),
                patch.object(pilot, "sandbox", side_effect=control) as run,
                contextlib.redirect_stderr(io.StringIO()),
            ):
                pilot.execute(doc, Path("."), "26.15.1")
            if authority == [True, True]:
                self.assertEqual(doc["comparison"], "passed")
                self.assertEqual(run.call_count, 2)
            else:
                self.assertEqual(doc["results"][-1]["status"], "not-run")
                self.assertEqual(doc["comparison"], "inconclusive")
                self.assertEqual(run.call_count, 1)

    def test_unreviewed_closure_and_changed_checksums_stop_acquisition(self):
        with tempfile.TemporaryDirectory() as tmp:
            with patch.object(pilot, "npm_install"), self.assertRaisesRegex(ValueError, "closure"):
                pilot.installation({"artifacts": {}}, Path(tmp))
            with (
                patch.object(pilot, "fetch", return_value="changed  node-v26.15.1-linux-x64.tar.xz"),
                self.assertRaisesRegex(ValueError, "checksum"),
            ):
                pilot.runtime(Path(tmp), "26.15.1")
            with (
                patch.object(pilot, "fetch", return_value="changed"),
                self.assertRaisesRegex(ValueError, "advisories"),
            ):
                pilot.audit()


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
        before = dict(
            status="failed",
            runtime="same",
            nx="24",
            reason=planning.BLOCKER["failure"],
            graphInput="abc",
            plugin=planning.BLOCKER["original"],
            singleBinding=True,
        )
        candidate = dict(before, plugin=planning.BLOCKER["candidate"])
        compare = planning.compare_blocker
        self.assertEqual(compare(before, candidate), "still failing")
        after = dict(candidate, status="passed", dualBinding=True)
        self.assertEqual(compare(before, after), "resolved in tested scope")
        for delta in [{"reason": "other failure"}, {"status": "inconclusive"}]:
            self.assertEqual(compare(before, candidate | delta), "inconclusive")
        for delta in [
            {"graphInput": "changed"},
            {"nx": "other"},
            {"runtime": "other"},
            {"plugin": before["plugin"]},
            {"dualBinding": False},
        ]:
            self.assertEqual(compare(before, after | delta), "inconclusive")
        for delta in [{"status": "passed"}, {"singleBinding": False}, {"reason": "other"}]:
            self.assertEqual(compare(before | delta, after), "inconclusive")
        for field in ("singleBinding", "dualBinding"):
            self.assertEqual(compare(before, candidate | {field: False}), "regression detected")

    def test_blocker_exit_requires_each_runtime_pair_to_resolve(self):
        def probe(row, work, node, archive):
            row.update(runtime=str(node), nx="24", graphInput="inputs", singleBinding=True)
            if row["baseline"] == "historical":
                row["plugin"] = planning.BLOCKER["original"]
                raise ValueError(planning.BLOCKER["failure"])
            row.update(plugin=planning.BLOCKER["candidate"], dualBinding=True)
            if fail_extra and not row["pinnedNode"]:
                raise rvb.Unavailable("missing")

        with (
            patch.object(cli, "blocker", probe),
            patch.object(
                sys, "argv", ["rvb.py", "blocker", "--control-archive", "old.tgz", "--node", "extra"]
            ),
            contextlib.redirect_stdout(io.StringIO()),
            contextlib.redirect_stderr(io.StringIO()),
        ):
            fail_extra = False
            self.assertEqual(cli.main(), 0)
            fail_extra = True
            self.assertEqual(cli.main(), 1)


if __name__ == "__main__":
    unittest.main()
