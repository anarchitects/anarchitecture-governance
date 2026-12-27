"""Run the packaged README example in an independent Cargo application."""

import os
from pathlib import Path
import subprocess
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

with tempfile.TemporaryDirectory(prefix="core-consumer-") as directory:
    consumer = Path(directory)
    with tarfile.open(RUST / "dist/package" / f"{DIRECTORY}.crate") as archive:
        archive.extractall(consumer, filter="data")
    for file in ("README.md", "CHANGELOG.md", "LICENSE", "NOTICE"):
        if (consumer / DIRECTORY / file).read_bytes() != (RUST / file).read_bytes():
            raise ValueError(f"Stale packaged {file}")
    readme = (consumer / DIRECTORY / "README.md").read_text()
    example = readme.split("```rust\n", 1)[1].split("```", 1)[0]
    dependencies = readme.split("```toml\n", 1)[1].split("```", 1)[0]
    if tomllib.loads(dependencies)["dependencies"][NAME] != f"={VERSION}":
        raise ValueError("README version differs from the packed crate")
    (consumer / "Cargo.toml").write_text(
        '[package]\nname = "consumer"\nversion = "0.0.0"\nedition = "2024"\n'
        + dependencies.replace(f'"={VERSION}"', f'{{ path = "{DIRECTORY}" }}')
    )
    (consumer / "src").mkdir()
    (consumer / "src/main.rs").write_text(example)
    env = {**os.environ, "RUSTUP_TOOLCHAIN": PIN, "CARGO_TARGET_DIR": str(consumer / "target")}
    command = ["cargo", "run", "--offline", "--quiet"]
    output = subprocess.check_output(command, cwd=consumer, env=env, text=True)
    if output.strip() != "2 findings":
        raise ValueError(output)
    print(f"{DIRECTORY} README passed with {output.strip()}")
    fixture = "composed-assessment.json"
    (consumer / fixture).write_bytes((RUST / "tests/fixtures" / fixture).read_bytes())
    composition = readme.split("```rust\n")[2].split("```", 1)[0]
    (consumer / "src/main.rs").write_text(composition)
    subprocess.run([*command, "--locked"], cwd=consumer, env=env, check=True)
    print(f"{DIRECTORY} composition example passed with complete and missing evidence")
