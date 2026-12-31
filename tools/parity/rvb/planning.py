"""Proof routing, distribution matrix and nx-rust regression policy for manual checks."""

import tomllib
from baseline import DEV, PACKAGES, PIN, ROOT, RUST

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


def compare_blocker(control, candidate):
    if (
        not candidate
        or control["status"] != "failed"
        or BLOCKER["failure"] not in control.get("reason", "")
        or not control.get("singleBinding")
        or control.get("plugin") != BLOCKER["original"]
        or candidate.get("plugin") != BLOCKER["candidate"]
        or control["plugin"] == candidate["plugin"]
        or any(not control.get(k) or control[k] != candidate.get(k) for k in ("graphInput", "runtime", "nx"))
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
