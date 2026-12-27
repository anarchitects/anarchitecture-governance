"""Run the packaged README example in an independent Cargo application."""

import hashlib
import os
from pathlib import Path
import subprocess
import sys
import tarfile
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[2]
RUST = ROOT / "packages/governance/core/rust"
PIN = tomllib.loads((ROOT / "rust-toolchain.toml").read_text())["toolchain"]["channel"]
PACKAGE = tomllib.loads((RUST / "Cargo.toml").read_text())["package"]
NAME = PACKAGE["name"]
VERSION = PACKAGE["version"]
DIRECTORY = f"{NAME}-{VERSION}"
if sys.argv[1:] not in ([], ["--registry"]):
    raise ValueError("Expected no arguments or --registry")
registry = sys.argv[1:] == ["--registry"]

with tempfile.TemporaryDirectory(prefix="core-consumer-") as directory:
    consumer = Path(directory)
    package = RUST / "dist/package" / f"{DIRECTORY}.crate"
    with tarfile.open(package) as archive:
        archive.extractall(consumer, filter="data")
    for file in ("README.md", "CHANGELOG.md", "LICENSE", "NOTICE"):
        if (consumer / DIRECTORY / file).read_bytes() != (RUST / file).read_bytes():
            raise ValueError(f"Stale packaged {file}")
    readme = (consumer / DIRECTORY / "README.md").read_text()
    example = readme.split("```rust\n", 1)[1].split("```", 1)[0]
    dependencies = readme.split("```toml\n", 1)[1].split("```", 1)[0]
    if tomllib.loads(dependencies)["dependencies"][NAME] != f"={VERSION}":
        raise ValueError("README version differs from the packed crate")
    if not registry:
        dependencies = dependencies.replace(f'"={VERSION}"', f'{{ path = "{DIRECTORY}" }}')
    (consumer / "Cargo.toml").write_text(
        '[package]\nname = "consumer"\nversion = "0.0.0"\nedition = "2024"\n' + dependencies
    )
    (consumer / "src").mkdir()
    (consumer / "src/main.rs").write_text(example)
    env = {**os.environ, "RUSTUP_TOOLCHAIN": PIN, "CARGO_TARGET_DIR": str(consumer / "target")}
    if registry:
        env["CARGO_HOME"] = str(consumer / "cargo-home")
        subprocess.run(["cargo", "fetch"], cwd=consumer, env=env, check=True)
        lock = tomllib.loads((consumer / "Cargo.lock").read_text())
        (installed,) = [p for p in lock["package"] if p["name"] == NAME]
        if (installed["version"] != VERSION
                or installed.get("source") != "registry+https://github.com/rust-lang/crates.io-index"
                or installed.get("checksum") != hashlib.sha256(package.read_bytes()).hexdigest()):
            raise ValueError("Installed Core differs from the verified crates.io download")
    command = ["cargo", "run", "--offline", "--quiet"]
    if registry:
        command.append("--locked")
    output = subprocess.check_output(command, cwd=consumer, env=env, text=True)
    if output.strip() != "2 findings":
        raise ValueError(output)
    print(f"{DIRECTORY} README passed with {output.strip()}")
    fixture = "composed-assessment.json"
    (consumer / fixture).write_bytes((RUST / "tests/fixtures" / fixture).read_bytes())
    composition = readme.split("```rust\n")[2].split("```", 1)[0]
    (consumer / "src/main.rs").write_text(composition)
    subprocess.run(["cargo", "run", "--frozen", "--quiet"], cwd=consumer, env=env, check=True)
    print(f"{DIRECTORY} composition example passed with complete and missing evidence")
