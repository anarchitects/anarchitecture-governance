"""Rehearse the two publisher clients using private, non-release artifacts."""

import base64
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tarfile
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[2]
CORE = ROOT / "packages/governance/core"
REPO = "https://github.com/anarchitects/anarchitecture-governance"


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def inventory(archive):
    with tarfile.open(archive) as files:
        return {member.name.split("/", 1)[1]: hashlib.sha256(files.extractfile(member).read()).hexdigest()
                for member in sorted(files.getmembers(), key=lambda item: item.name)}


def evidence(name, version, archive, repacked, paths):
    result = {"name": name, "version": version, "privateInput": sha(archive),
              "rehearsalPack": sha(repacked), "filesInPrivateInput": len(paths)}
    if sys.argv[1:] == ["--inventory"]:
        before, after = inventory(archive), inventory(repacked)
        changed = {path for path in before.keys() | after.keys() if before.get(path) != after.get(path)}
        if archive.suffix == ".tgz":
            if changed != {"package.json"}:
                raise ValueError("Unexpected npm staging delta")
            for label, file in (("inputIntegrity", archive), ("repackIntegrity", repacked)):
                digest = hashlib.sha512(file.read_bytes()).digest()
                result[label] = "sha512-" + base64.b64encode(digest).decode()
        elif changed != {".cargo_vcs_info.json", "Cargo.toml", "Cargo.toml.orig"}:
            raise ValueError("Unexpected Cargo staging delta")
        result.update(files=before, staging={path: after.get(path) for path in sorted(changed)})
    return result


def unpack(archive, destination, prefix):
    with tarfile.open(archive) as files:
        members = files.getmembers()
        names = {m.name for m in members}
        if (len(names) != len(members) or not all(m.isfile() for m in members)
                or any(not n.startswith(prefix + "/") or ".." in Path(n).parts
                       or Path(n).as_posix() != n for n in names)):
            raise ValueError("Unexpected archive member")
        files.extractall(destination, filter="data")
        return {name.split("/", 1)[1] for name in names}


def npm(work, env):
    version = json.loads((CORE / "package.json").read_text())["version"]
    archive = ROOT / f"dist/governance-core-portable/anarchitects-governance-core-{version}.tgz"
    paths = unpack(archive, work, "package")
    manifest = work / "package/package.json"
    pkg = json.loads(manifest.read_text())
    if (pkg["name"] != "@anarchitects/governance-core" or pkg["version"] != version
            or pkg.pop("private") is not True or "publishConfig" in pkg or "scripts" in pkg
            or pkg["repository"]["url"] != f"git+{REPO}.git"):
        raise ValueError("Expected private portable archive with the destination identity")
    manifest.write_text(json.dumps(pkg, indent=2) + "\n")
    # Keep target configuration outside the payload. This local workspace contains
    # only the standard publisher and uses an invalid registry plus forced dry run.
    project = "governance-core"
    (work / "package.json").write_text(json.dumps({"name": "rehearsal", "private": True}))
    (work / "nx.json").write_text(json.dumps({"release": {"projects": [project]}}))
    (work / "project.json").write_text(json.dumps({
        "name": project, "targets": {"nx-release-publish": {
            "executor": "@nx/js:release-publish", "options": {"packageRoot": "package"},
            "cache": False
        }}
    }))
    (work / "node_modules").symlink_to(ROOT / "node_modules", target_is_directory=True)
    env.update(NX_DAEMON="false", NX_ISOLATE_PLUGINS="false", NX_ANALYTICS="false",
               NX_NO_CLOUD="true", NX_DRY_RUN="true", NX_WORKSPACE_ROOT_PATH=str(work),
               npm_config_offline="true", npm_config_ignore_scripts="true",
               npm_config_registry="https://registry.invalid/", npm_config_dry_run="true")
    # Exercise the intended npm configuration without a publishing identity.
    # npm dry-run skips attestation generation. Verify the real bundle after release.
    publish_env = {**env, "npm_config_provenance": "true"}
    if subprocess.check_output(["npm", "config", "get", "provenance"], env=publish_env,
                               cwd=manifest.parent, text=True).strip() != "true":
        raise ValueError("Expected npm provenance to be requested")
    output = subprocess.check_output([
        "npm", "exec", "--offline", "--", "nx", "release", "publish", "-p", project,
        "--dry-run", "--registry=https://registry.invalid/", "--tag=next", "--access=public",
        "--outputStyle=static"
    ], env=publish_env, cwd=work, text=True)
    if "Would publish" not in output or "next" not in output:
        raise ValueError(output)
    # Nx uses packageRoot. Check what npm actually packs from that directory.
    subprocess.run(["npm", "pack", "--offline", "--ignore-scripts", "--silent",
                    "--pack-destination", str(work)],
                   stdout=subprocess.DEVNULL, cwd=manifest.parent, env={**env, "npm_config_dry_run": "false"}, check=True)
    repacked = work / archive.name
    if paths != unpack(repacked, work / "check", "package"):
        raise ValueError("Staging changed npm contents")
    for path in paths:
        before = (manifest.parent / path).read_bytes()
        if before != (work / "check/package" / path).read_bytes():
            raise ValueError(f"Staging changed {path}")
    if json.loads(manifest.read_text()) != pkg:
        raise ValueError("Staging changed npm metadata")
    print("Nx npm dry run passed on an isolated next channel (provenance requested, no attestation)", file=sys.stderr)
    return evidence(pkg["name"], version, archive, repacked, paths)


def cargo(work, env):
    package = tomllib.loads((CORE / "rust/Cargo.toml").read_text())["package"]
    name, version = package["name"], package["version"]
    archive = CORE / f"rust/dist/package/{name}-{version}.crate"
    crate = work / f"{name}-{version}"
    paths = unpack(archive, work, crate.name)
    if sys.argv[1:] == ["--inventory"]:
        vcs = json.loads((crate / ".cargo_vcs_info.json").read_text())
        if vcs != {"git": {"sha1": git("rev-parse", "HEAD")}, "path_in_vcs": "packages/governance/core/rust"}:
            raise ValueError("Expected clean Cargo source at HEAD")
    manifest = crate / "Cargo.toml"
    original = manifest.read_text()
    meta = tomllib.loads(original)["package"]
    if (meta["name"], meta["version"], meta["publish"], meta["repository"]) != (
        "anarchitects-governance-core", version, False, REPO
    ):
        raise ValueError("Expected private semantic crate with the destination identity")
    manifest.write_text(original.replace("publish = false", 'publish = ["crates-io"]'))
    # Only the dependency cache is shared. No credentials, config or build wrappers.
    home = work / "cargo"
    home.mkdir()
    registry = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo")) / "registry"
    (home / "registry").symlink_to(registry.resolve(), target_is_directory=True)
    env.update(CARGO_HOME=str(home), CARGO_NET_OFFLINE="true",
               RUSTUP_HOME=os.environ.get("RUSTUP_HOME", str(Path.home() / ".rustup")),
               RUSTUP_TOOLCHAIN=tomllib.loads((ROOT / "rust-toolchain.toml").read_text())["toolchain"]["channel"])
    subprocess.run(["cargo", "package", "--frozen", "--registry", "crates-io"],
                   cwd=crate, env=env, check=True)
    repacked = crate / "target/package" / archive.name
    if paths - {".cargo_vcs_info.json"} != unpack(repacked, work / "check", crate.name):
        raise ValueError("Staging changed crate contents")
    with tarfile.open(repacked) as files:
        staged = tomllib.loads(files.extractfile(f"{crate.name}/Cargo.toml").read().decode())
        if staged != tomllib.loads(manifest.read_text()) or staged["package"]["publish"] != ["crates-io"]:
            raise ValueError("Staging changed Cargo metadata")
        for path in ["README.md", "LICENSE", "NOTICE", "Cargo.lock", *(
            p.relative_to(crate).as_posix() for p in (crate / "src").rglob("*.rs")
        )]:
            if files.extractfile(f"{crate.name}/{path}").read() != (crate / path).read_bytes():
                raise ValueError(f"Staging changed {path}")
    record = evidence(name, version, archive, repacked, paths)
    # The publish client needs the index and can discard its scratch archive.
    if sys.argv[1:] == ["--check-crates-io"]:
        env.pop("CARGO_NET_OFFLINE")
        subprocess.run(["cargo", "publish", "--dry-run", "--locked", "--registry", "crates-io"],
                       cwd=crate, env=env, check=True)
    return record


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT, text=True).strip()


if sys.argv[1:] not in ([], ["--check-crates-io"], ["--inventory"]):
    raise ValueError("Expected --check-crates-io or --inventory")

with tempfile.TemporaryDirectory(prefix="core-dry-run-") as directory:
    scratch = Path(directory).resolve()
    units = []
    for runner in (npm, cargo):
        work = scratch / runner.__name__
        work.mkdir()
        units.append(runner(work, {"HOME": str(scratch), "PATH": os.environ["PATH"], "TMPDIR": str(scratch)}))
    print(json.dumps({
        "operation": "rehearsal", "publishable": False, "inputs": units,
        "checkout": git("rev-parse", "HEAD"), "dirty": bool(git("status", "--porcelain")),
        "cargoPublishDryRun": sys.argv[1:] == ["--check-crates-io"]
    }, indent=2))
