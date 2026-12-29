"""Manifest inputs, allowlisted selection and proof receipts for Governance #117."""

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
NAPI = "packages/governance/core/bindings/napi/Cargo.toml"
BLOCKER = {
    "issue": "anarchitects/anarchitecture-plugins#791",
    "dependency": "@anarchitects/nx-rust",
    "original": "0.0.4",
    "controlSha256": "b2d1588444d315e43dacc9dc802e05b4b2e7ea21705f80099e146ba6a2f41e9f",
    "candidate": DEV["devDependencies"]["@anarchitects/nx-rust"],
    "capability": "Node-API and WASM targets on the same Cargo member",
    "failure": "use separate members for wasm and nodeApi.",
}
# Proof IDs are also the execution allowlist. Upstream text never becomes a command.
SCOPE = {
    "npm": {"node"},
    "nx": {"blocker"},
    "cargo": {"compiler", "crates", "native"},
    "dbt": {"native", "wheel"},
    "python": {"wheel"},
    "bindings": {"compiler", "node", "blocker"},
}
ALL = set().union(*SCOPE.values())
ROUTES = {
    "node-lts": {"node", "blocker"},
    "yarn": {"blocker"},
    "nx-rust": {"blocker"},
    "rust": SCOPE["cargo"],
    "compiler": {"compiler"},
    "abi": {"node", "native", "wheel", "compiler"},
    "sdk": {"compiler", "native", "wheel"},
    "linker": {"compiler", "native"},
    "protocol": SCOPE["dbt"],
    "schema": SCOPE["dbt"],
    "skew": SCOPE["dbt"],
    "blocker": {"blocker"},
    "native-first": {"blocker"},
    "weekly": {"compiler", "blocker"},
    "monthly": {"node", "wheel", "blocker"},
    "daily": {"blocker"},
    "eol": ALL,
    "yank": ALL - {"compiler", "blocker"},
    "registry": ALL - {"compiler", "blocker"},
}
BROAD = {
    "os",
    "image",
    "libc",
    "security",
    "dependency",
    "lock",
    "release",
    "retirement",
    "transitive",
    "peer",
    "package-manager",
    "runtime",
    "upstream-fix",
    "breaking",
    "prerelease",
    "0.x",
    "unknown",
}


def changed(path):
    if path == "yarn.lock" or path.endswith("package.json"):
        return {"node", "blocker"}
    if path.endswith(("uv.lock", "pyproject.toml")):
        return {"wheel"}
    if path in ("Cargo.lock", "Cargo.toml", "rust-toolchain.toml"):
        return ALL
    if path == ".node-version":
        return ROUTES["node-lts"]
    if path in (".yarnrc.yml", "nx.json"):
        return SCOPE["nx"]
    for folder, proofs in (
        ("core/bindings", SCOPE["bindings"]),
        ("core/rust", ALL),
        ("core", {"node"}),
        ("cli-js", {"node"}),
        ("host-dbt", {"wheel"}),
        ("dbt", {"compiler", "native", "wheel"}),
        ("cli", {"native", "compiler"}),
        ("runtime", SCOPE["cargo"] | {"wheel"}),
    ):
        if path.startswith("packages/governance/" + folder + "/"):
            return proofs
    return ALL


def select(events, scope=None, paths=()):
    if not events and not paths and scope:
        return sorted(SCOPE[scope])
    selected = set().union(*(changed(path) for path in paths))
    for event in events:
        options = ROUTES.get(event, ALL)
        applicable = options & SCOPE[scope] if scope else options
        selected.update(applicable or ALL)
    # An inconsistent scope or missing signal must never be an empty green run.
    if not selected or "unknown" in events:
        return sorted(ALL)
    return sorted(selected)


def matrix():
    # These are claims/verification targets. No row becomes verified by appearing here.
    python = tomllib.loads((PACKAGES / "host-dbt/pyproject.toml").read_text())["project"]
    return {
        "compiler": {"operational": RUST, "candidate": "explicit Rust/Cargo pair"},
        "crates": {
            "required": ["core/rust", "runtime"],
            "minimum": tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]["package"][
                "rust-version"
            ],
        },
        "native": {
            "required": ["cli", "dbt"],
            "protocol": "agov.integration/1",
            "platforms": ".github/workflows/compatibility.yml#jobs.compatibility.strategy.matrix",
            "historical": "adapter pairing in publish-host.yml",
        },
        "node": {
            "required": {
                "runtime": PIN,
                "nodeApi": "darwin-arm64 N-API >=10, sync ESM",
                "fallback": "WASM including --no-addons",
            },
            "candidate": "other published-package LTS tuples",
            "historical": "npm next and Community proofs in docs/core-parity.md",
        },
        "wheel": {
            "required": "CPython " + python["requires-python"],
            "abi": "cp39-abi3",
            "platforms": "PyPI wheel tags for host-dbt",
            "unsupported": "musl",
            "source": "publish-host.yml build proof only",
        },
        "blocker": {
            **BLOCKER,
            "node": PIN,
            "proof": "nx show project governance-core-napi --json",
        },
    }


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


def report(args):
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
        environment=environment(metadata_only=args.watch),
        results=[],
        selection=select(args.event or [], args.scope, args.changed)
        if args.proof == "plan" or args.event or args.scope or args.changed
        else [args.proof],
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


def compare_blocker(control, candidate):
    if (
        not candidate
        or control["status"] != "failed"
        or BLOCKER["failure"] not in control.get("reason", "")
        or not control.get("singleBinding")
        or control.get("plugin") != BLOCKER["original"]
        or candidate.get("plugin") != BLOCKER["candidate"]
        or control["plugin"] == candidate["plugin"]
        or any(
            not control.get(k) or control[k] != candidate.get(k) for k in ("graphInput", "runtime", "nx")
        )
    ):
        return "inconclusive"
    if candidate["status"] == "failed":
        if candidate.get("singleBinding") is False or candidate.get("dualBinding") is False:
            return "regression detected"
        if candidate.get("singleBinding") and BLOCKER["failure"] in candidate.get("reason", ""):
            return "still failing"
    if candidate["status"] == "passed" and candidate.get("singleBinding") and candidate.get("dualBinding"):
        return "resolved in tested scope"
    return "inconclusive"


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
