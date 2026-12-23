"""Stage pinned external inputs without changing a consumer checkout."""

import hashlib
import io
import json
import os
from pathlib import Path
import shutil
import subprocess
import tarfile
import tomllib

ROOT = Path(__file__).resolve().parents[2]
BASE = json.loads((ROOT / "docs/community-baseline.json").read_text())
WORK = Path.cwd()
REPO = Path(os.environ["COMMUNITY_REPO"]).resolve()
COMMUNITY = WORK / "community"
PROJECTS = COMMUNITY / "packages/governance"
BUNDLE = WORK / "bundle"
PACKS = BUNDLE / "packs"
CORE = BASE["npm"]["name"]
VERSIONS = {
    "cli": ("0.6.4", "0.6.1"),
    "adapter-typescript": ("0.4.5", "0.4.2"),
    "extension-typescript": ("0.2.5", "0.2.2"),
    "adapter-dbt": ("0.1.11", "0.1.10"),
    "extension-dbt": ("0.1.12", "0.1.11"),
    "runtime-dbt": ("0.1.9", "0.1.8"),
}
PLUGINS = {"nx-governance": "0.13.0", "governance-adapter-nx": "0.3.0",
           "governance-extension-nx": "0.2.0"}


def check(condition, message):
    if not condition:
        raise ValueError(message)


def verify(path, digest):
    check(hashlib.sha256(path.read_bytes()).hexdigest() == digest, f"Digest mismatch: {path}")


def run(*args, cwd=ROOT):
    subprocess.run(args, cwd=cwd, check=True)


def snapshot():
    source = BASE["source"]
    def git(*args):
        return subprocess.check_output(["git", *args], cwd=REPO, text=True).strip()
    check(git("rev-parse", "HEAD") == source["commit"], "Reconcile Community HEAD with #4")
    check(git("rev-parse", "HEAD^{tree}") == source["tree"], "Unexpected Community tree")
    for path, oid in source["paths"].items():
        check(git("rev-parse", "HEAD:" + path) == oid, path)
    for name, digest in BASE["evidence"]["conformanceSha256"].items():
        verify(ROOT / "packages/governance/core/tests/conformance/v1" / name, digest)
    for path in ["rust/src", "rust/tests", "bindings/napi/src", "tests/conformance/v1"]:
        oid = git("rev-parse", source["commit"] + ":packages/governance/core/" + path)
        local = subprocess.check_output(["git", "rev-parse", "HEAD:packages/governance/core/" + path],
                                        text=True, cwd=ROOT).strip()
        check(oid == local, "Review baseline delta for " + path)
    COMMUNITY.mkdir(parents=True)
    archive = WORK / "community.tar"
    run("git", "archive", "-o", str(archive), source["commit"], cwd=REPO)
    with tarfile.open(archive) as files:
        files.extractall(COMMUNITY, filter="data")
    run("yarn", "install", "--immutable", "--mode=skip-build", cwd=COMMUNITY)
    run("yarn", "nx", "run-many", "-t", "build", "-p",
        ",".join("governance-" + key for key in VERSIONS), "--skipNxCache",
        "--output-style=static", cwd=COMMUNITY)


def stage():
    PACKS.mkdir(parents=True, exist_ok=True)
    retained = COMMUNITY / ".release/governance-809"
    for version, path in [("0.4.4", retained / "inputs/published-0.4.4.tgz"),
                          ("0.4.5", retained / "anarchitects-governance-core-0.4.5.tgz")]:
        verify(path, BASE["npm"]["archives"][version]["sha256"])
        shutil.copyfile(path, PACKS / f"{version}.tgz")
    verify(retained / "anarchitects-governance-core-0.0.1.crate", BASE["cargo"]["sha256"])
    shutil.copyfile(ROOT / "dist/governance-core-portable/anarchitects-governance-core-0.4.5.tgz",
                    PACKS / "candidate.tgz")
    for project, (version, _) in VERSIONS.items():
        path = PROJECTS / project
        manifest = json.loads((path / "package.json").read_text())
        check(manifest["version"] == version and manifest["dependencies"][CORE] == "^0.4.5", project)
        check((path / "dist/index.js").is_file(), project + " not built")
        run("npm", "pack", "--ignore-scripts", "--offline", "--cache", str(WORK / "npm"), "--loglevel=error",
            "--pack-destination", str(PACKS), cwd=path)
    for target, path in [
        ("ts", "adapter-typescript/tests/fixtures/typescript-adapter/workspace-behavior/npm-array"),
        ("dbt", "adapter-dbt/tests/fixtures/artifacts/valid-project"),
        ("current/src", "host-dbt/src"),
    ]:
        shutil.copytree(PROJECTS / path, BUNDLE / target, ignore=shutil.ignore_patterns("__pycache__"))
    shutil.copyfile(PROJECTS / "cli/tests/fixtures/standalone-cli/passing-profile.json",
                    BUNDLE / "profile.json")
    host = PROJECTS / "host-dbt"
    shutil.copyfile(host / "pyproject.toml", BUNDLE / "current/pyproject.toml")
    old = BASE["tags"]["governance-core@0.4.4"]["commit"]
    prior = subprocess.check_output(["git", "archive", old + ":packages/governance/host-dbt",
                                     "src", "pyproject.toml"], cwd=REPO)
    with tarfile.open(fileobj=io.BytesIO(prior)) as files:
        files.extractall(BUNDLE / "prior", filter="data")
    check(tomllib.loads((host / "pyproject.toml").read_text())["project"]["version"] == "0.0.11", "host")
    yaml = next(p for p in tomllib.loads((host / "uv.lock").read_text())["package"] if p["name"] == "pyyaml")
    check(yaml["sdist"]["url"].startswith("https://files.pythonhosted.org/"), "Unexpected PyYAML source")
    run("curl", "--fail", "--silent", "--show-error", yaml["sdist"]["url"],
        "--output", str(WORK / "pyyaml.tar.gz"))
    verify(WORK / "pyyaml.tar.gz", yaml["sdist"]["hash"].removeprefix("sha256:"))
    with tarfile.open(WORK / "pyyaml.tar.gz") as files:
        for member in files:
            if member.isfile() and "/lib/yaml/" in member.name and member.name.endswith(".py"):
                dest = BUNDLE / "host/yaml" / Path(member.name).name
                dest.parent.mkdir(parents=True, exist_ok=True)
                dest.write_bytes(files.extractfile(member).read())
    for path in ["packages/governance/core/tests/conformance", "tools/parity"]:
        shutil.copytree(ROOT / path, BUNDLE / path, ignore=shutil.ignore_patterns("__pycache__"))
    for path in ["tools/governance-cargo/trace-candidate.cjs", "tools/governance-cargo/verify-portable-entry.mjs",
                 "tools/fixtures/verify-core-surface.mjs", "packages/governance/core/tests/public-api.types.ts"]:
        (BUNDLE / path).parent.mkdir(exist_ok=True, parents=True)
        shutil.copyfile(ROOT / path, BUNDLE / path)
    (BUNDLE / "package.json").write_text('{"private":true,"type":"module"}')
    (BUNDLE / "versions.json").write_text(json.dumps({"consumers": VERSIONS, "plugins": PLUGINS}))


def contents(path, prefix):
    with tarfile.open(path) as archive:
        files = {}
        for member in archive:
            name = member.name.removeprefix(prefix + "/")
            check(member.isfile() and name != member.name and name not in files, member.name)
            files[name] = archive.extractfile(member).read()
        return files


def compare_npm_files(before, after, core):
    # #6: Vite 8.1.7 changed three outputs, including one content-addressed name.
    # stage() verifies the entire published tarball. Pin the new bytes separately.
    chunk = "dist/assessment-artifacts-DBvOfvGe.js"
    rebuilt = {
        "dist/assessment-artifacts-f0qG7Ri6.js": "0281ee753f490c95214aee0eb4839c05e97aa07b051d389ab562ac054f14cd08",
        "dist/assessment-runtime.js": "48d8c94c30ae036178762954a47dab2ea2eeb460944dc5ff645f6f0fa0450708",
        "dist/index.js": "9be9634467f48e89ca7e88043814a73a542c7c9c2863d0536c42d81c7f63d101",
    }
    check(chunk in before and len(before) == len(after) == 93, "npm contents")
    check(after.keys() == (before.keys() - {chunk}) | rebuilt.keys(), "npm paths")
    for path, digest in rebuilt.items():
        check(hashlib.sha256(after[path]).hexdigest() == digest, f"Unexpected build output: {path}")
    addon = "bindings/napi/dist/native/governance-core.node"
    check(after[addon] == (core / addon).read_bytes(), "Stale native addon")
    check(after["NOTICE"].startswith(before["NOTICE"]), "Lost attribution")
    allowed = {"README.md", "NOTICE", addon, "package.json"}
    for name in after.keys() - rebuilt.keys():
        if name.startswith("dist/extensions/") and name.endswith(".d.ts.map"):
            maps = [json.loads(data[name]) for data in [before, after]]
            for entry in maps:
                del entry["mappings"]
            check(maps[0] == maps[1], name)
        elif name not in allowed:
            check(before[name] == after[name], name)


def compare_archives():
    core = ROOT / "packages/governance/core"
    before = contents(PACKS / "0.4.5.tgz", "package")
    after = contents(PACKS / "candidate.tgz", "package")
    compare_npm_files(before, after, core)
    manifests = [json.loads(data["package.json"]) for data in [before, after]]
    check(manifests[1].get("private") is True, "Expected private npm candidate")
    for manifest in manifests:
        for field in ["description", "repository", "publishConfig", "private", "homepage"]:
            manifest.pop(field, None)
    check(manifests[0] == manifests[1], "npm contract changed")
    for project in VERSIONS:
        directory = subprocess.check_output([
            "node", "-p", "require.resolve('@anarchitects/governance-core/package.json')"
        ], cwd=PROJECTS / project, text=True).strip()
        installed = Path(directory).resolve().parent
        check(installed.is_relative_to(COMMUNITY / "node_modules"), project)
        check(all((installed / name).read_bytes() == data for name, data in before.items()), project)

    name = "anarchitects-governance-core-0.0.1"
    before = contents(COMMUNITY / ".release/governance-809" / (name + ".crate"), name)
    after = contents(core / "rust/dist/package" / (name + ".crate"), name)
    check(before.keys() == after.keys() and len(after) == 17, "crate contents")
    for file in before:
        if file in ("Cargo.toml", "Cargo.toml.orig"):
            manifests = [tomllib.loads(data[file].decode()) for data in [before, after]]
            check(manifests[1]["package"]["publish"] is False, file)
            for manifest in manifests:
                del manifest["package"]["publish"]
                if file == "Cargo.toml":
                    del manifest["package"]["repository"]
            check(manifests[0] == manifests[1], file)
        elif file not in ("README.md", ".cargo_vcs_info.json"):
            check(before[file] == after[file], file)
    print("Compared all 93 npm and 17 Cargo paths and verified six Community resolutions.")


if __name__ == "__main__":
    snapshot()
    stage()
    compare_archives()
    run("node", str(ROOT / "tools/parity/locks.mjs"), cwd=WORK)
