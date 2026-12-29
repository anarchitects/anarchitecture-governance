"""Fresh source builds, isolated graph probes and clean consumers."""

import json
import os
import platform
import re
import shutil
import subprocess
import sys
import tarfile
import urllib.request
from pathlib import Path

from baseline import (
    BLOCKER,
    DEV,
    HERE,
    NAPI,
    PIN,
    ROOT,
    RUST,
    Unavailable,
    Unsupported,
    identity,
    package,
    read,
    release_ref,
    require,
    run,
    sha,
)


def compiler(row, work, binary):
    suffix = ".exe" if os.name == "nt" else ""
    if row["baseline"] == "candidate" and not all(
        (binary / (name + suffix)).is_file() for name in ("rustc", "cargo")
    ):
        raise Unavailable("Expected candidate bin directory with both rustc and cargo")
    env = dict(
        os.environ,
        PATH=str(binary) + os.pathsep + os.environ["PATH"],
        CARGO_TARGET_DIR=str(work / "target"),
        CARGO_INCREMENTAL="0",
    )
    for key in ("RUSTC", "RUSTDOC", "RUSTC_WRAPPER", "RUSTC_WORKSPACE_WRAPPER"):
        env.pop(key, None)
    rust = run(row, ROOT, "rustc", "-vV", env=env)
    cargo = run(row, ROOT, "cargo", "-V", env=env)
    row["runtime"] = {"rustc": rust, "cargo": cargo}
    if not rust or not cargo:
        raise Unavailable("Missing compiler metadata")
    version = rust.split()[1]
    require(cargo.split()[1] == version, "Mixed Rust and Cargo toolchain")
    if row["baseline"] == "operational":
        require(version == RUST, "Expected pinned Rust toolchain")
    tests = run(
        row,
        ROOT,
        "cargo",
        "test",
        "--frozen",
        "-p",
        package("core/rust")["name"],
        "-p",
        package("cli")["name"],
        "-p",
        package("dbt")["name"],
        env=env,
    )
    row["assertions"] = identity(sorted(re.findall(r"^test (.+) \.\.\. ok$", tests, re.M)))
    row["tests"] = sum(map(int, re.findall(r"test result: ok. (\d+) passed", tests)))
    require(row["tests"] > 0, "Empty test suite")


def node_info(row, node, work):
    info = run(
        row,
        work,
        node,
        "-p",
        "JSON.stringify({version:process.versions.node,"
        "napi:process.versions.napi,abi:process.versions.modules,arch:process.arch,"
        "os:process.platform,lts:process.release.lts})",
    )
    row["runtime"] = json.loads(info)
    row["runtime"]["sha256"] = sha(node)
    return row["runtime"]["version"]


def config_files(work):
    files = (
        "nx.json",
        "tools/governance-cargo/nx-rust.cjs",
        "packages/governance/core/rust/project.json",
        "package.json",
        "yarn.lock",
        "Cargo.toml",
        "Cargo.lock",
        NAPI,
        "packages/governance/core/package.json",
        "packages/governance/core/rust/Cargo.toml",
        "packages/governance/core/bindings/napi/project.json",
    )
    return {f: sha(work / f) for f in files}


def blocker(row, work, node, archive):
    version = node_info(row, node, ROOT)
    if row["pinnedNode"]:
        require(version == PIN, "Expected pinned Node")
    # Keep the immutable dependency closure. Only the historical probe substitutes
    # the verified 0.0.4 package, which has the same dependencies and peers.
    subprocess.run(["git", "checkout-index", "--all", f"--prefix={work}/"], cwd=ROOT, check=True)
    inputs = config_files(work)
    if inputs != config_files(ROOT):
        raise Unavailable("Stage or revert local graph input changes before comparison")
    run(
        row,
        work,
        "yarn",
        "install",
        "--immutable",
        "--mode=skip-build",
        env=dict(os.environ, YARN_ENABLE_NETWORK="false"),
    )
    plugin = work / "node_modules" / BLOCKER["dependency"]
    current = read(plugin / "package.json")
    require(current["version"] == BLOCKER["candidate"], "Unexpected installed plugin")
    if row["baseline"] == "historical":
        # Verify the private copy we extract, never replace the caller's installation.
        copy = work.parent / "control.tgz"
        shutil.copyfile(archive, copy)
        row["archiveSha256"] = sha(copy)
        require(row["archiveSha256"] == BLOCKER["controlSha256"], "Unexpected historical archive")
        with tarfile.open(copy, "r:gz") as package_tar:
            package_tar.extractall(work.parent, filter="data")
        plugin.rename(work.parent / "current")
        (work.parent / "package").rename(plugin)
    installed = read(plugin / "package.json")
    row["plugin"] = installed["version"]
    row["nx"] = read(work / "node_modules/nx/package.json")["version"]
    require(
        installed["name"] == BLOCKER["dependency"]
        and row["nx"] == DEV["devDependencies"]["nx"]
        and all(installed.get(k) == current.get(k) for k in ("dependencies", "peerDependencies")),
        "Recheck the blocker control and installed graph",
    )
    env = dict(
        os.environ,
        PATH=str(node.parent) + os.pathsep + os.environ["PATH"],
        NX_NO_CLOUD="true",
        NX_DAEMON="false",
        NX_ISOLATE_PLUGINS="false",
        NX_SKIP_NX_CACHE="true",
        NX_WORKSPACE_DATA_DIRECTORY=str(work / ".nx/single"),
        CARGO_NET_OFFLINE="true",
    )
    cmd = (
        node,
        Path("node_modules/nx") / read(work / "node_modules/nx/package.json")["bin"]["nx"],
        "show",
        "project",
        "governance-core-napi",
        "--json",
    )
    config = read(work / "nx.json")
    # Exercise #791 directly on both versions with the same 0.0.4 option set.
    rust = config["plugins"][0]
    rust["plugin"] = BLOCKER["dependency"]
    options = rust["options"]
    options.pop("isolateDiscovery", None)
    member = options["members"][NAPI]
    options["members"][member["wasm"]["semanticManifest"]].pop("stageBuilds")
    member["nodeApi"]["native"].pop("localCache")
    row["graphInput"] = identity([inputs, config])
    node_api = member.pop("nodeApi")
    (work / "nx.json").write_text(json.dumps(config))
    graph = json.loads(run(row, work, *cmd, env=env))
    targets = graph["targets"]
    row["singleBinding"] = "wasm-prepare" in targets and "node-prepare" not in targets
    require(row["singleBinding"], "Single binding regression")
    member["nodeApi"] = node_api
    (work / "nx.json").write_text(json.dumps(config))
    env["NX_WORKSPACE_DATA_DIRECTORY"] = str(work / ".nx/dual")
    targets = json.loads(run(row, work, *cmd, env=env))["targets"]
    row["dualBinding"] = {"wasm-prepare", "node-prepare"} <= targets.keys()
    require(row["dualBinding"], "Both bindings required")


def isolated_env(work):
    env = {
        k: v
        for k, v in os.environ.items()
        if k in ("PATH", "SystemRoot", "TMPDIR", "TMP", "TEMP", "LANG", "LC_ALL", "RUSTUP_HOME")
    }
    env.update(
        HOME=str(work),
        CARGO_HOME=str(work / "cargo"),
        UV_NO_CACHE="1",
        npm_config_cache=str(work / "npm"),
        PYTHONNOUSERSITE="1",
    )
    env["RUSTUP_TOOLCHAIN"] = RUST
    env["RUSTUP_HOME"] = os.environ.get("RUSTUP_HOME", str(Path.home() / ".rustup"))
    return env


def npm_install(row, work):
    env = isolated_env(work)
    (work / "package.json").write_text('{"private":true}')
    packages = [package(f) for f in ("core", "cli-js")]
    row["npm"] = run(row, work, "npm", "--version", env=env)
    run(
        row,
        work,
        "npm",
        "install",
        "--no-audit",
        "--no-fund",
        "--ignore-scripts",
        "--registry=https://registry.npmjs.org",
        "--save-exact",
        *(p["name"] + "@" + p["version"] for p in packages),
        env=env,
    )
    lock = read(work / "package-lock.json")["packages"]
    for p in packages:
        entry = lock["node_modules/" + p["name"]]
        require(
            entry["version"] == p["version"]
            and entry["resolved"].startswith("https://registry.npmjs.org/")
            and entry["integrity"].startswith("sha512-")
            and not entry.get("link"),
            "Expected exact registry tarball",
        )
    row["artifacts"] = {name: [entry["version"], entry["integrity"]] for name, entry in lock.items() if name}
    row["lock"] = sha(work / "package-lock.json")
    row["releases"] = [release_ref(p["name"].split("/")[1], p["version"]) for p in packages]


def node_consumer(row, work, node):
    version = node_info(row, node, work)
    runtime = row["runtime"]
    require(
        runtime["arch"] == architecture() and runtime["os"] == sys.platform,
        "Emulation or mismatched Node host",
    )
    if row["baseline"] == "consumer":
        require(version == PIN, "Start with the exact pinned Node runtime")
    if version.split(".")[0] not in ("22", "24", "26") or not runtime.get("lts"):
        raise Unsupported("Outside the current LTS experiment")
    native = (
        sys.platform == "darwin"
        and runtime["arch"] == "arm64"
        and version == PIN
        and int(runtime["napi"]) >= 10
    )
    env = isolated_env(work)
    row["backends"] = []
    for flags, backend in [([], "node-api" if native else "wasm"), (["--no-addons"], "wasm")]:
        result = run(
            row, work, node, *flags, HERE / "node.mjs", backend, package("cli-js")["version"], env=env
        )
        require(result == backend, "Unexpected backend")
        row["backends"].append(result)


def architecture():
    machine = platform.machine().lower()
    return {"aarch64": "arm64", "amd64": "x64", "x86_64": "x64"}.get(machine, machine)


def crate_bytes(row, work, folder):
    import tarfile

    p = package(folder)
    name, version = p["name"], p["version"]
    label = name + "-" + version
    with urllib.request.urlopen(f"https://index.crates.io/an/ar/{name}", timeout=30) as response:
        entry = next((e for e in map(json.loads, response) if e["vers"] == version), None)
    if entry is None or entry["yanked"]:
        raise Unavailable(f"{label} missing or yanked")
    path = work / (label + ".crate")
    with urllib.request.urlopen(
        f"https://static.crates.io/crates/{name}/{label}.crate", timeout=40
    ) as response:
        path.write_bytes(response.read())
    require(sha(path) == entry["cksum"], "Registry checksum mismatch")
    with tarfile.open(path) as archive:
        source = json.load(archive.extractfile(label + "/.cargo_vcs_info.json"))["git"]["sha1"]
    row.setdefault("artifacts", {})[label] = {"sha256": sha(path), "source": source}
    return path


def rust_consumer(row, work, folder):
    archive = crate_bytes(row, work, folder)
    row["runtime"] = run(row, work, "rustc", "-vV", env=isolated_env(work))
    row["cargo"] = run(row, work, "cargo", "-V", env=isolated_env(work))
    require(row["runtime"].split()[1] == row["cargo"].split()[1] == RUST, "Expected pinned compiler")
    flag = "--core" if folder == "core/rust" else "--runtime"
    row["examples"] = run(
        row,
        work,
        sys.executable,
        ROOT / "tools/governance-cargo/qualify-crate.py",
        "--registry",
        flag,
        archive,
        env=isolated_env(work),
    ).splitlines()


def stage(row, work):
    # Source installation is a producer. Consumer checks never run cargo install.
    env = isolated_env(work)
    row["runtime"] = run(row, work, "rustc", "-vV", env=isolated_env(work))
    row["cargo"] = run(row, work, "cargo", "-V", env=isolated_env(work))
    require(row["runtime"].split()[1] == row["cargo"].split()[1] == RUST, "Expected pinned compiler")
    row["binaries"] = {}
    for folder, dest, binary in (("cli", "cli", "agov"), ("dbt", "adapter", "agov-adapter-dbt")):
        p = package(folder)
        archive = crate_bytes(row, work, folder)
        run(
            row,
            work,
            "cargo",
            "install",
            "--locked",
            "--version",
            "=" + p["version"],
            p["name"],
            "--root",
            work / dest,
            env=env,
        )
        (cached,) = (work / "cargo/registry/cache").glob("*/" + archive.name)
        require(sha(cached) == sha(archive), "Installed crate differs")
        target = dest + "/bin/" + binary + (".exe" if os.name == "nt" else "")
        row["binaries"][target] = sha(work / target)
    (work / "bundle.json").write_text(json.dumps({k: row[k] for k in ("binaries", "artifacts", "runtime")}))


def verify_bundle(row, bundle):
    data = read(bundle / "bundle.json")
    row.update(binaries={}, artifacts={}, runtime=data["runtime"], protocol="agov.integration/1")
    for folder, target in (("cli", "cli/bin/agov"), ("dbt", "adapter/bin/agov-adapter-dbt")):
        if folder == "cli" and row.get("proof") == "wheel":
            continue
        p = package(folder)
        name = p["name"] + "-" + p["version"]
        require(sha(bundle / (name + ".crate")) == data["artifacts"][name]["sha256"], "Stale bundle")
        path = target + (".exe" if os.name == "nt" else "")
        require(sha(bundle / path) == data["binaries"][path], "Changed executable")
        row["artifacts"][name] = data["artifacts"][name]
        row["binaries"][path] = data["binaries"][path]
    if not data["runtime"].startswith("rustc " + RUST + " "):
        raise Unavailable("Bundle built with a different Rust baseline")


def host(row, bundle, work, python=None):
    verify_bundle(row, bundle)
    env = isolated_env(work)
    env["RUNNER_TEMP"] = str(bundle)
    folder, target, dist = "cli", "agov", bundle
    if python:
        folder, target, dist = "host-dbt", "python", work
        install_wheel(row, work, python, env)
    row["checks"] = run(
        row,
        ROOT,
        sys.executable,
        ROOT / "tools/release/check-host.py",
        target,
        package(folder)["version"],
        dist,
        env=env,
    ).splitlines()


def install_wheel(row, work, python, env):
    p = package("host-dbt")
    runtime = json.loads(
        run(
            row,
            work,
            python,
            "-I",
            "-c",
            "import json,platform,sysconfig;print(json.dumps([platform.python_implementation(),"
            "platform.python_version(),platform.machine(),sysconfig.get_config_var('SOABI')]))",
        )
    )
    row["python"] = runtime
    if (
        runtime[0] != "CPython"
        or runtime[2] != platform.machine()
        or not (3, 9) <= tuple(map(int, runtime[1].split(".")[:2])) < (4, 0)
    ):
        raise Unsupported("Requires native CPython >=3.9,<4")
    with urllib.request.urlopen(f"https://pypi.org/pypi/{p['name']}/{p['version']}/json", timeout=30) as r:
        release = json.load(r)
    arch = architecture()
    tag = {
        "linux": "manylinux_2_28_" + ("aarch64" if arch == "arm64" else "x86_64"),
        "darwin": "macosx_" + ("11_0_arm64" if arch == "arm64" else "10_12_x86_64"),
        "win32": "win_" + ("arm64" if arch == "arm64" else "amd64"),
    }.get(sys.platform)
    if not tag or arch not in {"x64", "arm64"}:
        raise Unsupported("No declared native wheel")
    if sys.platform == "linux":
        libc, version = platform.libc_ver()
        if libc != "glibc" or tuple(map(int, version.split(".")[:2])) < (2, 28):
            raise Unsupported("Wheel requires glibc >=2.28")
    wheel = next(
        (item for item in release["urls"] if item["filename"].endswith("-cp39-abi3-" + tag + ".whl")), None
    )
    if not wheel or wheel["yanked"]:
        raise Unavailable("Wheel missing or yanked")
    path = work / wheel["filename"]
    require(
        path.parent == work and wheel["url"].startswith("https://files.pythonhosted.org/"), "Wheel origin"
    )
    cached = work.parent / path.name
    if not cached.exists():
        with urllib.request.urlopen(wheel["url"], timeout=45) as r:
            cached.write_bytes(r.read())
    shutil.copyfile(cached, path)
    require(sha(path) == wheel["digests"]["sha256"], "Wheel digest mismatch")
    row["artifacts"][path.name] = {"sha256": sha(path)}
    row["wheel"] = sha(path)
    row["release"] = release_ref("governance-host-dbt", p["version"])
    venv = work / "venv"
    run(row, work, "uv", "venv", "--no-python-downloads", "--python", python, venv, env=env)
    bin_dir = venv / ("Scripts" if os.name == "nt" else "bin")
    run(
        row,
        work,
        "uv",
        "pip",
        "install",
        "--only-binary=:all:",
        "--python",
        bin_dir / "python",
        "--default-index",
        "https://pypi.org/simple",
        path,
        env=env,
    )
    env["PATH"] = str(bin_dir) + os.pathsep + env["PATH"]
    require(shutil.which("dbt-governance", path=str(bin_dir)), "Missing installed dbt host")
    row["installed"] = json.loads(
        run(row, work, "uv", "pip", "list", "--format", "json", "--python", bin_dir / "python", env=env)
    )
    actual = run(
        row, work, bin_dir / "python", "-I", "-c", "import platform;print(platform.python_version())", env=env
    )
    require(actual == runtime[1], "Wheel tested with wrong interpreter")
