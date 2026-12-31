"""Manifest inputs and shared proof receipts for Governance #117."""

import hashlib
import json
import os
import platform
import re
import subprocess
import sys
import time
from datetime import datetime, timezone
from pathlib import Path

import tomllib

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
PACKAGES = ROOT / "packages/governance"
PIN = (ROOT / ".node-version").read_text().strip()
RUST = tomllib.loads((ROOT / "rust-toolchain.toml").read_text())["toolchain"]["channel"]
DEV = json.loads((ROOT / "package.json").read_text())


def sha(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def identity(data):
    return hashlib.sha256(json.dumps(data, sort_keys=True).encode()).hexdigest()


def read(path):
    return json.loads(Path(path).read_text(encoding="utf-8"))


def package(folder):
    location = PACKAGES / folder
    if (location / "package.json").exists():
        data = read(location / "package.json")
    elif (location / "pyproject.toml").exists():
        data = tomllib.loads((location / "pyproject.toml").read_text())["project"]
    else:
        data = tomllib.loads((location / "Cargo.toml").read_text())["package"]
    return {k: data[k] for k in ("name", "version")}


def release_ref(project, version):
    tag = f"{project}@{version}"
    return {"tag": tag, "commit": probe("git", "rev-parse", "--verify", f"refs/tags/{tag}^{{commit}}")}


def probe(*cmd):
    try:
        return subprocess.check_output(cmd, cwd=ROOT, stderr=subprocess.STDOUT, timeout=15, text=True).strip()
    except (OSError, subprocess.SubprocessError):
        return None


def environment(metadata_only=False):
    system = platform.system()
    return dict(
        os=system,
        version=platform.mac_ver()[0] or platform.version(),
        distro=platform.freedesktop_os_release().get("PRETTY_NAME") if system == "Linux" else None,
        kernel=platform.release(),
        arch=platform.machine(),
        libc=platform.libc_ver(),
        image=os.getenv("ImageOS"),
        imageVersion=os.getenv("ImageVersion"),
        runner=os.getenv("RVB_RUNNER"),
        sdk=probe("xcrun", "--sdk", "macosx", "--show-sdk-version"),
        linker=probe("ld", "-v") if system == "Darwin" else probe("ld", "--version"),
        cc=probe("cc", "--version"),
        # A rustup proxy can download tools even for a version query.
        cargo=None if metadata_only else probe("cargo", "-V"),
        rustc=None if metadata_only else probe("rustc", "-V"),
        node=probe("node", "-v"),
        uv=probe("uv", "--version"),
        driver=platform.python_version(),
    )


def baseline():
    files = [
        ".node-version",
        "package.json",
        "yarn.lock",
        "nx.json",
        ".yarnrc.yml",
        "rust-toolchain.toml",
        "Cargo.toml",
        "Cargo.lock",
        "packages/governance/host-dbt/uv.lock",
        "packages/governance/host-dbt/pyproject.toml",
    ]
    files += [
        member + "/Cargo.toml"
        for member in tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]["members"]
    ]
    files += ["packages/governance/core/package.json", "packages/governance/cli-js/package.json"]
    pins = DEV["devDependencies"]
    return dict(
        node=PIN,
        rust=RUST,
        yarn=DEV["packageManager"],
        dev={k: pins[k] for k in ("nx", "@anarchitects/nx-rust", "typescript", "@nxlv/python")},
        locks={name: sha(ROOT / name) for name in files},
        packages={
            f: package(f) for f in ("core", "cli-js", "core/rust", "runtime", "cli", "dbt", "host-dbt")
        },
    )


def report(selection, *, metadata_only=False):
    proofs = [
        *HERE.glob("*.py"),
        ROOT / ".github/workflows/rvb.yml",
        ROOT / ".github/workflows/rvb-watch.yml",
        *HERE.glob("*.mjs"),
        ROOT / "tools/release/check-host.py",
        ROOT / "tools/governance-cargo/qualify-crate.py",
        PACKAGES / "core/tests/conformance/architecture.mjs",
        PACKAGES / "core/rust/tests/fixtures/generation.json",
    ]
    for folder in ("cli/tests", "dbt/tests", "core/rust/tests"):
        proofs.extend(p for p in (PACKAGES / folder).rglob("*") if p.is_file())
    revision = probe("git", "rev-parse", "HEAD")
    if os.getenv("GITHUB_SHA") and os.environ["GITHUB_SHA"] != revision:
        raise ValueError("Unexpected checkout")
    require(revision and re.fullmatch("[a-f0-9]{40}", revision), "Missing source revision")
    run = os.getenv("GITHUB_RUN_ID")
    return dict(
        schema=1,
        repository="anarchitects/anarchitecture-governance",
        issue=117,
        source=revision,
        dirty=bool(probe("git", "status", "--porcelain")),
        proofDigest=identity({str(p.relative_to(ROOT)): sha(p) for p in proofs}),
        command=sys.argv[1:],
        observed=datetime.now(timezone.utc).isoformat(),
        run=f"https://github.com/{os.environ['GITHUB_REPOSITORY']}/actions/runs/{run}" if run else "local",
        operational=baseline(),
        environment=environment(metadata_only=metadata_only),
        results=[],
        selection=selection,
    )


class Unavailable(Exception):
    pass


class Unsupported(Exception):
    pass


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def run(row, cwd, *args, env=None, timeout=300):
    cmd = list(map(str, args))
    record = {"argv": [a.replace(str(cwd), ".") for a in cmd]}
    row.setdefault("commands", []).append(record)
    result = subprocess.run(
        cmd,
        cwd=cwd,
        env=env,
        text=True,
        encoding="utf-8",
        errors="replace",
        capture_output=True,
        timeout=timeout,
    )
    record["exit"] = result.returncode
    if result.returncode:
        message = (result.stdout + result.stderr)[-1800:]
        if any(
            s in message
            for s in (
                "EAI_AGAIN",
                "ENOTFOUND",
                "ECONNRESET",
                "E404",
                "Could not resolve host",
                "failed to download",
            )
        ):
            raise Unavailable(message)
        raise ValueError(message)
    return result.stdout.strip()


def measure(doc, proof, kind, action, **inputs):
    row = dict(proof=proof, baseline=kind, status="not-run", **inputs)
    doc["results"].append(row)
    start = time.monotonic()
    try:
        action(row)
        row["status"] = "passed"
    except Unsupported as exc:
        row.update(status="unsupported", reason=str(exc))
    except (Unavailable, OSError, subprocess.TimeoutExpired) as exc:
        row.update(status="inconclusive", reason=str(exc))
    except (ValueError, KeyError, subprocess.CalledProcessError) as exc:
        row.update(status="failed", reason=str(exc))
    row["seconds"] = round(time.monotonic() - start, 2)
    print(proof, kind, row["status"], row.get("reason", "")[-320:], file=sys.stderr)
    return row


def compare(control, candidate):
    if not candidate or control["status"] != "passed":
        return "inconclusive"
    if (
        not control.get("runtime")
        or not candidate.get("runtime")
        or control["runtime"] == candidate["runtime"]
    ):
        return "inconclusive"
    if candidate["status"] == "passed":
        if candidate.get("tests") != control.get("tests") or candidate.get("assertions") != control.get(
            "assertions"
        ):
            return "regression detected"
        return "passed"
    return "regression detected" if candidate["status"] == "failed" else "inconclusive"
