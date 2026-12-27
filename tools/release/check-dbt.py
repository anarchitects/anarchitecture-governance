"""Install the selected dbt crate outside the checkout and exercise its public protocol."""

import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import tempfile
import tomllib


def require(condition, message):
    if not condition:
        raise ValueError(message)


parser = argparse.ArgumentParser()
parser.add_argument("archive", type=Path)
parser.add_argument("--registry", action="store_true")
args = parser.parse_args()
source = Path("packages/governance/dbt")
name = "anarchitects-governance-dbt"
manifest = (source / "Cargo.toml").read_text()
version = tomllib.loads(manifest)["package"]["version"]
prefix = f"{name}-{version}"
require(args.archive.name == prefix + ".crate", "Unexpected dbt package")
with args.archive.open("rb") as stream:
    subprocess.run([sys.executable, "-I", "tools/release/inspect-archive.py", "cargo",
                    name, version, os.environ["GITHUB_SHA"],
                    "https://github.com/anarchitects/anarchitecture-governance", manifest],
                   stdin=stream, check=True)

with tempfile.TemporaryDirectory(prefix="dbt-consumer-") as directory:
    root = Path(directory)
    with tarfile.open(args.archive) as archive:
        archive.extractall(root, filter="data")
    package = root / prefix
    for filename in ("README.md", "CHANGELOG.md", "LICENSE", "NOTICE"):
        require((package / filename).read_bytes() == (source / filename).read_bytes(), filename)
    readme = (package / "README.md").read_text()
    require(f"cargo install --locked --version {version} {name} " in readme, "README version")

    env = dict(os.environ, CARGO_TARGET_DIR=str(root / "target"))
    install = ["cargo", "install", "--locked", "--root", str(root)]
    if args.registry:
        env["CARGO_HOME"] = str(root / "cargo")
        install.extend(["--registry", "crates-io", "--version", "=" + version, name])
    else:
        install.extend(["--path", str(package)])
    subprocess.run(install, cwd=root, env=env, check=True)
    if args.registry:
        cached, = (root / "cargo/registry/cache").glob("*/" + args.archive.name)
        require(cached.read_bytes() == args.archive.read_bytes(), "Registry install differs from download")

    project = root / "project"
    target = project / "target"
    target.mkdir(parents=True)
    paths = {"base": str(project), "root": str(project)}

    def request(operation, **inputs):
        payload = {"protocol": "agov.integration/1", "adapter": "dbt",
                   "operation": operation, "input": dict(inputs, options={})}
        output = subprocess.check_output([root / "bin/agov-adapter-dbt"], cwd=project,
                                         input=json.dumps(payload).encode(), timeout=60)
        return json.loads(output)["result"]

    # Read the example inputs as data. Never execute commands from a README.
    for marker, path in [("YAML", project / "dbt_project.yml"), ("JSON", target / "manifest.json")]:
        data = readme.split(f"<<'{marker}'\n", 1)[1].split(f"\n{marker}\n", 1)[0]
        path.write_text(data + "\n")
    example = request("extract", **paths)
    require(example["adapterResult"]["nodes"][0]["id"] == "model.shop.orders", "README extraction")

    fixture = package / "tests/fixtures/contract-enforcement"
    shutil.copyfile(fixture / "dbt_project.yml", project / "dbt_project.yml")
    shutil.copyfile(fixture / "manifest.json", target / "manifest.json")
    extracted = request("extract", **paths)
    result = request("interpret", workspace=extracted["adapterResult"], profile=extracted["defaultProfile"])
    findings = sorted((v["subjectId"], v["severity"]) for v in result["violations"]
                      if v["ruleId"] == "dbt/public-models-require-contract")
    require(findings == [("model.contract_check.daily_cash", "warning"),
                         ("model.contract_check.disabled", "warning")], findings)
    print(f"{prefix} passed README extraction and contract enforcement checks")
