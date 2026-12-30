"""Inject a semantic change and a compile failure only in a disposable Git clone."""

import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]


def check(condition, message):
    if not condition:
        raise ValueError(message)


with tempfile.TemporaryDirectory(prefix="core-invalidation-") as directory:
    scratch = Path(directory).resolve()
    work = scratch / "checkout"
    env = {k: v for k, v in os.environ.items() if not k.startswith("NX_")}
    env.pop("FORCE_COLOR", None)
    env.update(NX_DAEMON="false", NX_ISOLATE_PLUGINS="false", NX_NO_CLOUD="true",
               NX_DISABLE_REMOTE_CACHE="true", NX_ANALYTICS="false", CARGO_NET_OFFLINE="true",
               YARN_ENABLE_NETWORK="false",
               npm_config_offline="true", npm_config_cache=str(scratch / "npm"), NO_COLOR="1")
    subprocess.run(["git", "clone", "--quiet", "--no-hardlinks", str(ROOT), str(work)], check=True)
    subprocess.run(["git", "remote", "remove", "origin"], cwd=work, check=True)

    def yarn(*args, fail=False):
        result = subprocess.run(["yarn", *args], env=env, cwd=work, text=True,
                                stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        if bool(result.returncode) != fail:
            raise RuntimeError(result.stdout + result.stderr)
        return result.stdout + result.stderr if fail else result.stdout

    yarn("install", "--immutable")
    core = work / "packages/governance/core"
    rust = core / "rust/src/workspace.rs"
    original = rust.read_text()
    edited = original.replace('json!("unknown")', 'json!("parity-probe")', 1)
    check(edited != original, "Missing node default")
    version = json.loads((core / "package.json").read_text())["version"]
    paths = [
        core / "rust/dist/native/libanarchitects_governance_core.rlib",
        core / "bindings/napi/dist/native/governance-core.node",
        work / "dist/governance-core-wasm/anarchitects_governance_core_napi_bg.wasm",
        core / "dist/index.js",
        core / "dist/index.d.ts",
        work / f"dist/governance-core-portable/anarchitects-governance-core-{version}.tgz",
    ]
    command = ["nx", "run", "governance-core:pack-portable-candidate", "--output-style=static"]

    def pack(expected):
        log = yarn(*command)
        for task in ["governance-core-rust:cargo-build", "governance-core-napi:cargo-build",
                     "governance-core-napi:wasm-build", "governance-core:build", "governance-core:pack-portable-candidate"]:
            check(task in log, log)
        app = Path(tempfile.mkdtemp(dir=scratch))
        (app / "package.json").write_text('{"private":true}')
        subprocess.run(["npm", "install", "--offline", "--ignore-scripts", "--no-audit",
                        "--no-fund", str(paths[-1])], env=env, cwd=app, check=True)
        js = ("import {buildGovernanceWorkspace as build} from '@anarchitects/governance-core';"
              "console.log(build({nodes:[{id:'one'}]}).nodes[0].kind)")
        for flags in [[], ["--no-addons"]]:
            result = subprocess.check_output(["node", *flags, "--input-type=module", "-e", js],
                                             env=env, cwd=app, text=True)
            check(result.strip() == expected, (expected, result))
        return [hashlib.sha256(p.read_bytes()).hexdigest() for p in paths], log

    initial, cold = pack("unknown")
    check("[local cache]" not in cold, cold)
    script = core / "bindings/napi/build.rs"
    reviewed = script.read_text()
    script.write_text(reviewed + "\n// Unreviewed script change\n")
    rejection = yarn("nx", "run", "governance-core-napi:cargo-build-check",
                     "--excludeTaskDependencies", "--output-style=static", fail=True)
    check("Review the frozen crates.io selection" in rejection and not paths[1].exists(), rejection)
    script.write_text(reviewed)
    rust.write_text(edited)
    affected = json.loads(yarn("nx", "show", "projects", "--affected", "--files=" +
                               str(rust.relative_to(work)), "--json"))
    check(sorted(affected) == ["governance-architecture-rust", "governance-bitol-rust", "governance-cli",
                               "governance-cli-rust", "governance-core",
                               "governance-core-napi", "governance-core-rust", "governance-dbt-rust",
                               "governance-host-dbt", "governance-runtime-rust"], affected)
    changed, _ = pack("parity-probe")
    check([a != b for a, b in zip(initial, changed)] == [True, True, True, False, False, True], changed)
    print("Rust change reached the rlib, addon, WASM, archive and both installed paths. JS stayed unchanged.")
    for path in [core / "rust/dist", core / "bindings/napi/dist", core / "dist", paths[2].parent, paths[-1].parent]:
        shutil.rmtree(path)
    rust.write_text(original + '\ncompile_error!("parity-negative-control");\n')
    failure = yarn(*command, fail=True)
    check("parity-negative-control" in failure, failure)
    check(not any(paths[index].exists() for index in (0, 1, 2, 5)), "Build escaped failed prerequisite")
    rust.write_text(original)
    restored, log = pack("unknown")
    check(restored == initial, "Original package was not restored")
    hits = [line for line in log.splitlines() if "[local cache]" in line]
    check(len(hits) == 3, log)
    for task in ("governance-core-napi:cargo-build-compile",
                 "governance-core-rust:cargo-build-compile", "governance-core:build"):
        check(any(task in line.split() for line in hits), log)
    print("Three local producer cache hits. Fresh pack and install passed.")
    print("Failed compilation blocked packaging. Restored baseline matches all six digests.")
