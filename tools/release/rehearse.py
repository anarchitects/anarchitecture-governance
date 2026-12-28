"""Rehearse publisher clients without upload credentials or publication."""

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
    if sys.argv[1:] == ["--inventory"] or sys.argv[1:2] == ["--npm"]:
        before, after = inventory(archive), inventory(repacked)
        changed = {path for path in before.keys() | after.keys() if before.get(path) != after.get(path)}
        if archive.suffix == ".tgz":
            if changed != {"package.json"}:
                raise ValueError("Unexpected npm staging delta")
            for label, file in (("inputIntegrity", archive), ("repackIntegrity", repacked)):
                digest = hashlib.sha512(file.read_bytes()).digest()
                result[label] = "sha512-" + base64.b64encode(digest).decode()
        elif changed:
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


def npm_workspace(work, project):
    # Keep target configuration outside the payload. This local workspace contains
    # only the pinned standard publisher. Never load the candidate as an Nx plugin.
    (work / "package.json").write_text(json.dumps({"name": "rehearsal", "private": True}))
    (work / "nx.json").write_text(json.dumps({"release": {"projects": [project]}}))
    (work / "project.json").write_text(json.dumps({
        "name": project, "targets": {"nx-release-publish": {
            "executor": "@nx/js:release-publish", "options": {"packageRoot": "package"},
            "cache": False
        }}
    }))
    (work / "node_modules").symlink_to(ROOT / "node_modules", target_is_directory=True)


def npm(work, env):
    version = json.loads((CORE / "package.json").read_text())["version"]
    archive = ROOT / f"dist/governance-core-portable/anarchitects-governance-core-{version}.tgz"
    return stage_npm(work, env, "core", CORE, version, archive)


def stage_npm(work, env, unit, source, version, archive):
    project = "governance-" + unit
    paths = unpack(archive, work, "package")
    manifest = work / "package/package.json"
    pkg = json.loads(manifest.read_text())
    if (pkg["name"] != "@anarchitects/" + project or pkg["version"] != version
            or pkg.pop("private") is not True or "publishConfig" in pkg or "scripts" in pkg
            or pkg["repository"]["url"] != f"git+{REPO}.git"):
        raise ValueError("Expected private npm archive with the destination identity")
    if unit == "cli":
        pkg.pop("nx")
    for name in ("README.md", "LICENSE", "NOTICE"):
        actual = (manifest.parent / name).read_bytes()
        expected = (source / name).read_bytes()
        if actual != expected and not (unit == "core" and name == "NOTICE" and actual.startswith(expected)):
            raise ValueError(f"Unexpected {name} in {project}")
    manifest.write_text(json.dumps(pkg, indent=2) + "\n")
    npm_workspace(work, project)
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
        "--dry-run", "--registry=https://registry.invalid/", "--tag=latest", "--access=public",
        "--outputStyle=static"
    ], env=publish_env, cwd=work, text=True)
    if "Would publish" not in output or "latest" not in output:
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
    print(f"{project} Nx npm dry run passed on an isolated latest channel (provenance requested, no attestation)", file=sys.stderr)
    return evidence(pkg["name"], version, archive, repacked, paths)


def cargo(work, env):
    revision = git("rev-parse", "HEAD")
    if git("status", "--porcelain"):
        raise ValueError("Cargo transport requires a clean checkout")
    manifest = subprocess.check_output(
        ["git", "show", "HEAD:packages/governance/core/rust/Cargo.toml"], cwd=ROOT
    ).decode()
    package = tomllib.loads(manifest)["package"]
    name, version = package["name"], package["version"]
    if name != "anarchitects-governance-core" or package["publish"] != ["crates-io"]:
        raise ValueError("Expected the reviewed crates.io-only Core manifest")
    archive = CORE / f"rust/dist/package/{name}-{version}.crate"
    approved = archive.read_bytes()
    subprocess.run([sys.executable, "-I", str(ROOT / "tools/release/inspect-archive.py"),
                    "cargo", name, version, revision, REPO, manifest], input=approved, check=True)

    # Work outside the checkout with an empty Cargo home. Only reuse downloaded
    # dependencies. The committed manifest and Git metadata must survive transport.
    home = work / "cargo"
    home.mkdir()
    registry = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo")) / "registry"
    (home / "registry").symlink_to(registry.resolve(), target_is_directory=True)
    env.update(CARGO_HOME=str(home), CARGO_TARGET_DIR=str(work / "target"),
               RUSTUP_HOME=os.environ.get("RUSTUP_HOME", str(Path.home() / ".rustup")),
               RUSTUP_TOOLCHAIN=tomllib.loads((ROOT / "rust-toolchain.toml").read_text())["toolchain"]["channel"])
    options = ["--manifest-path", str(ROOT / "Cargo.toml"), "-p", name, "--registry", "crates-io"]
    output = work / "target/package"
    if "--check-crates-io" in sys.argv[1:]:
        subprocess.run(["cargo", "publish", "--locked", "--dry-run", *options],
                       cwd=work, env=env, check=True)
        output /= "tmp-crate"
    else:
        subprocess.run(["cargo", "package", "--frozen", *options], cwd=work, env=env, check=True)
    repacked = output / archive.name
    if repacked.read_bytes() != approved or archive.read_bytes() != approved:
        raise ValueError("Cargo transport changed the reviewed archive")
    if git("rev-parse", "HEAD") != revision or git("status", "--porcelain"):
        raise ValueError("Checkout changed during Cargo rehearsal")
    return evidence(name, version, archive, repacked, inventory(archive))


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT, text=True).strip()


def npm_release(destination):
    destination.mkdir(parents=True, exist_ok=False)
    units = {}
    for unit, source in [("core", CORE), ("cli", CORE.parent / "cli-js")]:
        version = json.loads((source / "package.json").read_text())["version"]
        filename = f"anarchitects-governance-{unit}-{version}.tgz"
        with tempfile.TemporaryDirectory() as tmp:
            home = Path(tmp).resolve()
            work = home / "workspace"
            work.mkdir()
            env = {"HOME": str(home), "PATH": os.environ["PATH"], "TMPDIR": str(home)}
            if unit == "core":
                archive = ROOT / "dist/governance-core-portable" / filename
            else:
                subprocess.run(["npm", "pack", "--ignore-scripts", "--offline", "--silent",
                                "--pack-destination", str(home)], cwd=source, env=env, check=True)
                archive = home / filename
            units[unit] = stage_npm(work, env, unit, source, version, archive)
            output = destination / (unit + ".tgz")
            output.write_bytes((work / filename).read_bytes())
            inspect_npm(unit, version, output, source)
    (destination / "inventory.json").write_text(json.dumps(units, indent=2) + "\n")


def inspect_npm(unit, version, archive, source):
    with archive.open("rb") as stream:
        subprocess.run([sys.executable, "-I", str(ROOT / "tools/release/inspect-archive.py"),
                        "npm", "@anarchitects/governance-" + unit, version, git("rev-parse", "HEAD"),
                        REPO, (source / "package.json").read_text()], stdin=stream, check=True)


def restore_npm(unit, archive, work):
    # The workflow has already checked the signed digest. Prove that npm will
    # reproduce those bytes from the isolated packageRoot used by Nx.
    source = CORE if unit == "core" else CORE.parent / "cli-js"
    version = json.loads((source / "package.json").read_text())["version"]
    inspect_npm(unit, version, archive, source)
    work.mkdir()
    unpack(archive, work, "package")
    npm_workspace(work, "governance-" + unit)
    subprocess.run(["npm", "pack", "--ignore-scripts", "--offline", "--silent",
                    "--pack-destination", str(work)], cwd=work / "package", check=True)
    if (work / f"anarchitects-governance-{unit}-{version}.tgz").read_bytes() != archive.read_bytes():
        raise ValueError("npm transport differs from signed archive")


if len(sys.argv) == 3 and sys.argv[1] == "--npm":
    npm_release(Path(sys.argv[2]).resolve())
    sys.exit(0)
if len(sys.argv) == 5 and sys.argv[1] == "--restore-npm" and sys.argv[2] in ("core", "cli"):
    restore_npm(sys.argv[2], Path(sys.argv[3]).resolve(), Path(sys.argv[4]).resolve())
    sys.exit(0)

if sys.argv[1:] not in ([], ["--check-crates-io"], ["--inventory"]):
    raise ValueError("Expected --check-crates-io or --inventory")

with tempfile.TemporaryDirectory(prefix="core-dry-run-") as directory:
    scratch = Path(directory).resolve()
    units = []
    for runner in ((cargo,) if sys.argv[1:] == ["--check-crates-io"] else (npm, cargo)):
        work = scratch / runner.__name__
        work.mkdir()
        units.append(runner(work, {"HOME": str(scratch), "PATH": os.environ["PATH"], "TMPDIR": str(scratch)}))
    print(json.dumps({
        "operation": "rehearsal", "publishable": False, "inputs": units,
        "checkout": git("rev-parse", "HEAD"), "dirty": bool(git("status", "--porcelain")),
        "cargoPublishDryRun": sys.argv[1:] == ["--check-crates-io"]
    }, indent=2))
