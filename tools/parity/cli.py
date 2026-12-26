"""Optional local comparison against an isolated, installed npm CLI and Community fixtures."""

import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

VALIDATION = ("profile validate", "workspace validate", "check")
COMMANDS = (*VALIDATION, "inspect", "dependencies", "assess", "metrics", "violations",
            "signals", "recommendations", "assess --include-top-signals", "inspect --domain billing",
            "dependencies --type static", "metrics --weakest 2", "signals --source policy",
            "violations --severity warning", "recommendations --priority high")


def invoke(executable, args, cwd, native):
    env = os.environ.copy()
    env.pop("AGOV_NODE_CLI", None)
    if native:
        env["PATH"] = str(cwd / "empty")
    result = subprocess.run([executable, *args], cwd=cwd, env=env, capture_output=True, timeout=30)
    if result.returncode not in range(4) or bool(result.stdout) == bool(result.stderr):
        raise ValueError(f"Unexpected exit or output streams for {executable} {args}")
    body = json.loads(result.stdout or result.stderr)
    # Both processes have their own clock. Graph signal IDs also vary per run.
    for signal in body.get("assessment", body).get("signals", []):
        if not signal.pop("createdAt"):
            raise ValueError("Missing signal creation time")
        if signal["source"] == "graph" and not signal.pop("id").startswith("signal-"):
            raise ValueError("Invalid graph signal ID")
    return result.returncode, bool(result.stderr), body


def compare(native, npm, fixtures):
    check = unittest.TestCase()
    count = 0
    with tempfile.TemporaryDirectory() as work:
        for name in ("valid-json", "valid-yaml", "failing-policy", "invalid-workspace", "invalid-profile"):
            folder = fixtures / name
            workspace, = folder.glob("governance.workspace.*")
            for command in VALIDATION if name.startswith("invalid") else COMMANDS:
                args = [*command.split(), "--format", "json"]
                if not command.startswith("profile"):
                    args.extend(["--workspace", workspace])
                if not command.startswith(("workspace", "inspect", "dependencies")):
                    args.extend(["--profile", folder / "profile.json"])
                reference = invoke(npm, args, Path(work), False)
                actual = invoke(native, args, Path(work), True)
                check.assertEqual(reference, actual, f"{name} / {command}")
                count += 1
    print(f"{count} matching CLI results, streams and exit codes")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("native", type=Path)
    parser.add_argument("npm", type=Path)
    parser.add_argument("fixtures", type=Path)
    options = parser.parse_args()
    compare(options.native.resolve(), options.npm.resolve(), options.fixtures.resolve())
