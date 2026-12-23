"""Run #7 from the repository root. Preparation reads public registries, consumers run offline."""

import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
SOURCE = json.loads((ROOT / "docs/community-baseline.json").read_text())["source"]
IMAGE = "node@sha256:115c0283a4266dd3efe6c0cd3841738842d8fd66fb8b4fd2eebbaee2ff7d27b8"
PYTHON = "cpython-3.12.16-linux-x86_64-gnu"
ENV = {k: v for k, v in os.environ.items() if not k.startswith("NX_")}
ENV.update(NX_DAEMON="false", NX_ISOLATE_PLUGINS="false", NX_NO_CLOUD="true",
           NX_ANALYTICS="false", CARGO_NET_OFFLINE="true", YARN_ENABLE_NETWORK="false",
           COMMUNITY_REPO=str(Path(ENV.get("COMMUNITY_REPO", "../anarchitecture-community")).resolve()),
           GIT_TERMINAL_PROMPT="0", COPYFILE_DISABLE="1")


def fingerprint():
    ref = subprocess.check_output(["git", "ls-remote", "--refs", SOURCE["repository"] + ".git",
                                   "refs/heads/main"], env=ENV, text=True).split()
    if ref != [SOURCE["commit"], "refs/heads/main"]:
        raise ValueError(f"Reconcile Community with #4 and rerun before acceptance: {ref}")
    print("Community main", ref[0], flush=True)


def linux(work, python):
    # Stream only the consumer inputs. No sibling checkout, host mounts or network.
    with subprocess.Popen(["tar", "--no-xattrs", "-cf", "-", "-C", str(work), "bundle",
                           "npm/_cacache", "-C", str(python.parent), python.name],
                          stdout=subprocess.PIPE, env=ENV) as archive:
        subprocess.run(["docker", "run", "--rm", "-i", "--network=none", "--pull=never",
                        "--platform=linux/amd64", "--user=node", "--workdir=/tmp",
                        "-e", f"PARITY_PYTHON=/tmp/{python.name}/bin/python3", IMAGE, "sh", "-ec",
                        "tar -xf - && cd bundle && node tools/parity/matrix.mjs"],
                       stdin=archive.stdout, check=True, env=ENV)
        if archive.wait() != 0:
            raise RuntimeError("Incomplete Linux input transfer")


with tempfile.TemporaryDirectory(prefix="core-matrix-") as directory:
    work = Path(directory).resolve()
    python = ROOT / "tmp/core-parity/python" / PYTHON
    if not (python / "bin/python3").is_file():
        raise ValueError("Provision Linux Python as described in docs/core-parity.md")
    fingerprint()
    for target in ["verify-registries", "verify-community-history", "qualify-core"]:
        subprocess.run(["yarn", "nx", "run", "workspace-checks:" + target, "--output-style=static"],
                       check=True, env={**ENV, "CORE_PARITY_FRESH": "1"}, cwd=ROOT)
    subprocess.run([sys.executable, str(ROOT / "tools/parity/prepare.py")],
                   cwd=work, env=ENV, check=True)
    # Discard dependency warm-up installs before either compiler-free test.
    shutil.rmtree(work / "bundle/node_modules")
    linux(work, python)
    subprocess.run(["node", "tools/parity/matrix.mjs"], cwd=work / "bundle", check=True,
                   env={"PATH": ENV["PATH"], "HOME": str(work), "PARITY_PYTHON": sys.executable})
    fingerprint()
