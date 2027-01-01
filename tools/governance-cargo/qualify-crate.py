"""Run the packaged README example in an independent Cargo application."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tarfile
import tempfile
import tomllib

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--registry", action="store_true")
archives = parser.add_mutually_exclusive_group()
archives.add_argument("--runtime", type=Path, metavar="ARCHIVE")
archives.add_argument("--core", type=Path, metavar="ARCHIVE")
archives.add_argument("--bitol", type=Path, metavar="ARCHIVE")
args = parser.parse_args()
registry = args.registry
ROOT = Path(__file__).resolve().parents[2]
if args.bitol:
    project, expected = "bitol", "odcs:orders passed"
elif args.runtime:
    project, expected = "runtime", "/schemaVersion"
else:
    project, expected = "core/rust", "2 findings"
RUST = ROOT / "packages/governance" / project
PIN = tomllib.loads((ROOT / "rust-toolchain.toml").read_text())["toolchain"]["channel"]
PACKAGE = tomllib.loads((RUST / "Cargo.toml").read_text())["package"]
NAME = PACKAGE["name"]
VERSION = PACKAGE["version"]
DIRECTORY = f"{NAME}-{VERSION}"
with tempfile.TemporaryDirectory(prefix="governance-consumer-") as directory:
    consumer = Path(directory)
    package = args.bitol or args.runtime or args.core or RUST / "dist/package" / f"{DIRECTORY}.crate"
    if args.bitol:
        with package.open("rb") as stream:
            subprocess.run([
                sys.executable, "-I", ROOT / "tools/release/inspect-archive.py", "cargo",
                NAME, VERSION, os.environ["GITHUB_SHA"],
                "https://github.com/anarchitects/anarchitecture-governance",
                (RUST / "Cargo.toml").read_text(),
            ], stdin=stream, check=True)
    with tarfile.open(package) as archive:
        if args.runtime and os.environ.get("GITHUB_SHA"):
            vcs = json.load(archive.extractfile(f"{DIRECTORY}/.cargo_vcs_info.json"))
            if vcs["git"] != {"sha1": os.environ["GITHUB_SHA"]}:
                raise ValueError("Unexpected crate source")
        archive.extractall(consumer, filter="data")
    for file in ("README.md", "CHANGELOG.md", "LICENSE", "NOTICE"):
        if (consumer / DIRECTORY / file).read_bytes() != (RUST / file).read_bytes():
            raise ValueError(f"Stale packaged {file}")
    readme = (consumer / DIRECTORY / "README.md").read_text()
    examples = [block.split("```", 1)[0] for block in readme.split("```rust\n")[1:]]
    dependencies = readme.split("```toml\n", 1)[1].split("```", 1)[0]
    if tomllib.loads(dependencies)["dependencies"][NAME] != f"={VERSION}":
        raise ValueError("README version differs from the packed crate")
    if not registry:
        dependencies = dependencies.replace(f'"={VERSION}"', f'{{ path = "{DIRECTORY}" }}')
    (consumer / "Cargo.toml").write_text(
        '[package]\nname = "consumer"\nversion = "0.0.0"\nedition = "2024"\n' + dependencies
    )
    (consumer / "src").mkdir()
    (consumer / "src/main.rs").write_text(examples[0])
    env = {**os.environ, "RUSTUP_TOOLCHAIN": PIN, "CARGO_TARGET_DIR": str(consumer / "target")}
    if registry:
        env["CARGO_HOME"] = str(consumer / "cargo-home")
        subprocess.run(["cargo", "fetch"], cwd=consumer, env=env, check=True)
        lock = tomllib.loads((consumer / "Cargo.lock").read_text())
        (installed,) = [p for p in lock["package"] if p["name"] == NAME]
        if (installed["version"] != VERSION
                or installed.get("source") != "registry+https://github.com/rust-lang/crates.io-index"
                or installed.get("checksum") != hashlib.sha256(package.read_bytes()).hexdigest()):
            raise ValueError("Installed crate differs from the verified crates.io download")
    command = ["cargo", "run", "--offline", "--quiet"]
    if registry:
        command.append("--locked")
    output = subprocess.check_output(command, cwd=consumer, env=env, text=True)
    if output.strip() != expected:
        raise ValueError(output)
    print(f"{DIRECTORY} README passed with {output.strip()}")
    if args.runtime:
        for key, name in (("id", "plan"), ("workspaceId", "app")):
            (consumer / f"{name}.json").write_text(json.dumps({
                key: name, "nodes": [{"id": "orders"}], "relations": []
            }))
        (consumer / "src/main.rs").write_text(examples[2])
        output = subprocess.check_output(["cargo", "run", "--frozen", "--quiet"],
                                         cwd=consumer, env=env, text=True)
        if output.strip() != "not-assessed":
            raise ValueError(output)
        print(f"{DIRECTORY} independent inventories passed")
    elif project == "core/rust":
        for index, fixture in enumerate(("composed-assessment.json", "generation.json"), start=1):
            (consumer / fixture).write_bytes((RUST / "tests/fixtures" / fixture).read_bytes())
            (consumer / "src/main.rs").write_text(examples[index])
            subprocess.run(["cargo", "run", "--frozen", "--quiet"], cwd=consumer, env=env, check=True)
            print(f"{DIRECTORY} example passed with {fixture}")
