"""Check the packed documentation and exercise an installed host away from the checkout."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import tempfile
import zipfile


def require(condition, message):
    if not condition:
        raise ValueError(message)


host, version = sys.argv[1:3]
require(host in {"agov", "python"}, "Unknown host")
cli = host == "agov"
dist = Path(sys.argv[3] if len(sys.argv) > 3 else "dist")
package = Path("packages/governance") / ("cli" if cli else "host-dbt")
runner = Path(os.environ["RUNNER_TEMP"])
extension = ".exe" if os.name == "nt" else ""
adapter = runner / "adapter/bin" / ("agov-adapter-dbt" + extension)
prefix = ("anarchitects-governance-cli-" if cli else "anarchitecture_dbt_governance-") + version
archive = dist / (prefix + (".crate" if cli else ".tar.gz"))
if cli or archive.exists():
    with tarfile.open(archive) as source:
        for name in ("README.md", "LICENSE", "NOTICE"):
            require(source.extractfile(f"{prefix}/{name}").read() == (package / name).read_bytes(), name)
        if cli and os.environ.get("GITHUB_SHA"):
            vcs = json.load(source.extractfile(f"{prefix}/.cargo_vcs_info.json"))
            require(vcs["git"] == {"sha1": os.environ["GITHUB_SHA"]}, "Unexpected crate source")

if cli:
    executable = runner / "cli/bin" / ("agov" + extension)
else:
    executable = shutil.which("dbt-governance")
    wheel, = dist.glob(f"{prefix}-*.whl")
    with zipfile.ZipFile(wheel) as binary:
        info = f"{prefix}.dist-info"
        metadata = binary.read(f"{info}/METADATA").decode().replace("\r\n", "\n")
        readme = (package / "README.md").read_text(encoding="utf-8")
        require(metadata.rstrip().endswith(readme.rstrip()), "Wheel README")
        for name in ("LICENSE", "NOTICE"):
            require(binary.read(f"{info}/licenses/{name}") == (package / name).read_bytes(), name)

with tempfile.TemporaryDirectory() as folder:
    root = Path(folder)
    empty = root / "empty"
    empty.mkdir()
    env = dict(os.environ, PATH=str(empty), AGOV_ADAPTER_DBT=str(adapter))
    for key in ("PYTHONPATH", "DBT_GOVERNANCE_RUNTIME"):
        env.pop(key, None)

    def run(*args, expected=0):
        result = subprocess.run([executable, *args], cwd=root, env=env, capture_output=True,
                                encoding="utf-8", timeout=90)
        require(result.returncode == expected, (args, result.returncode, result.stdout, result.stderr))
        return result.stdout

    if cli:
        require(run("--version").strip() == version, "CLI version")
        inputs = root / "reconciliation"
        shutil.copytree(package / "tests/fixtures/reconciliation", inputs)
        args = ["--environment", inputs / "environment.json", "--plan", inputs / "plan.json"]
        report = json.loads(run("reconcile", *args))
        require(report["coverage"]["outcomes"] == {"satisfied": 2}, "CLI reconciliation")
        require("method-boundary" in run("explain", *args, "--expectation", "method-boundary",
                                         "--format", "markdown"), "CLI explanation")
        path = inputs / "implementation.json"
        workspace = json.loads(path.read_text())
        edge, = [r for r in workspace["relations"] if r["id"] == "method-pack"]
        edge["kind"] = "dependency"
        path.write_text(json.dumps(workspace))
        violation = json.loads(run("reconcile", *args, expected=1))["findings"][0]
        require(violation["category"] == "forbidden-dependency", "CLI boundary")
        advice = json.loads(run("plan", *args, "--fail-on", "none"))["recommendations"][0]
        require(advice["findingId"] == violation["id"] and advice["executed"] is False,
                "CLI advisory plan")
    else:
        require("Native dbt integration verified." in run("doctor"), "Python doctor")

    for fixture, score, status in (("simple-project", 62, 0), ("layered-project", 45, 1),
                                   ("missing", None, 3 if cli else 2)):
        project = root / fixture
        (project / "target").mkdir(parents=True)
        fixtures = Path("packages/governance/dbt/tests/fixtures")
        source = fixtures / (fixture if score is not None else "simple-project")
        shutil.copy(source / "dbt_project.yml", project)
        if score is not None:
            shutil.copy(source / "manifest.json", project / "target")
        args = (["--adapter", "dbt", "--root", project, "--format", "json"] if cli
                else ["--project-dir", project, "--json"])
        output = run("check", *args, expected=status)
        if score is not None:
            report = json.loads(output)
            assessment = (report if cli else report["result"])["assessment"]
            require(assessment["health"]["score"] == score, fixture)
        print(f"{host} {version} {fixture} score={score} exit={status}")
