"""One expiring Linux x64 Node consumer pilot. Only the watch can select a version."""

import hashlib
import json
import os
import platform
import shutil
import subprocess
import sys
import tarfile
import tempfile
import urllib.request
from datetime import datetime, timedelta, timezone
from pathlib import Path

from acquisition import NODE_INDEX, NoRedirect, fetch, npm_install, version
from baseline import (
    PIN,
    ROOT,
    compare,
    identity,
    measure,
    package,
    read,
    report,
    require,
    sha,
)

REPO = "anarchitects/anarchitecture-governance"
START = "2026-12-30"
END = "2027-01-27"
LIMIT = 5
IMAGE = "ubuntu@sha256:2cdbdced2e493da98397988c0b9d4da21e8d4e4294a9bda51ee17d2df95e246a"
FIXTURES = (
    "tools/parity/rvb/node.mjs",
    "packages/governance/core/tests/conformance/architecture.mjs",
    "packages/governance/core/rust/tests/fixtures/generation.json",
)
# The reviewed Linux control, first candidate and their respective license texts.
CONTROL = "e18f625c59096773a08eabc889e41a9b44a265478ca3ad36441b66f8216dde17"
FIRST = "382e7f8a496c242fcfa2063d23d7904cb5b0629a6cb059e26548f047511e41ae"
LICENSES = {
    24: "0d3371e921ea91519c5fb046f169eb2fb3ac3a9cee53d06a7e87604425dc491b",
    26: "1566d3e45ef9276ddbf693d9eb7e4fa60d25261c13f9feebb800158294d88cc8",
}
# Fixed installation observed in #117. Stop on any closure or advisory change.
ADVISORIES = "f828e1488a638b970e88cc3e9993d34a8fb1fc02bd5e160b8ced2df99016d217"
CLOSURE = {
    "node_modules/@anarchitects/governance-cli": [
        "0.6.6",
        "sha512-uPgSZWy0baCCrSkm9pZSP8Zflqprfq9Q4gde+SydbZ+WC+Cxdjpg+URpiKmn/ookcmqECJcchtxHPr7yqmgGog==",
    ],
    "node_modules/@anarchitects/governance-core": [
        "0.4.7",
        "sha512-7kxd05geoti44qvNcBRCFSrnAFW7UevZLmoUZGL4PXxf+iMSwMlU+RU6wikWFt72ZSNuSIcMehZLRcyUBEe3jg==",
    ],
    "node_modules/yaml": [
        "2.9.1",
        "sha512-3NxN8+78OdzbT7C/WjGsyfPAtJaN3FNDsWxv7Y7mcDsT/oOmgW8BpyQQFFBnvZE3j9Y2Sdz1ULFLezL7Eb2yFw==",
    ],
}


# Bind the complete pilot and its local imports. Manual proofs and their tests
# remain in the broader report digest, outside the scheduled execution grant.
PILOT_FILES = (
    *FIXTURES,
    ".node-version",
    ".github/workflows/rvb-watch.yml",
    "tools/parity/rvb/pilot.py",
    "tools/parity/rvb/acquisition.py",
    "tools/parity/rvb/baseline.py",
)


def now():
    return datetime.now(timezone.utc)


def scope():
    return identity(
        {
            "files": {name: sha(ROOT / name) for name in PILOT_FILES},
            # npm_install reads only these package identities. Exact closure and
            # registry hashes are pinned in this controller, independently of Nx.
            "packages": {folder: package(folder) for folder in ("core", "cli-js")},
        }
    )


def inactive_reason(env, instant):
    if env.get("GITHUB_REPOSITORY") != REPO or env.get("GITHUB_REF") != "refs/heads/main":
        return "Only Governance main is eligible."
    if env.get("GITHUB_EVENT_NAME") != "schedule":
        return "Manual watches collect metadata only."
    if env.get("GITHUB_RUN_ATTEMPT") != "1":
        return "Reruns cannot start a candidate."
    if instant.date().isoformat() < START:
        return f"The pilot starts on {START} UTC."
    if instant.date().isoformat() >= END:
        return f"The pilot expired on {END} UTC."
    if not env.get("RVB_NODE_PILOT"):
        return "RVB_NODE_PILOT is unset."
    if PIN != "24.24.0":
        return "The pinned Node control changed."
    if env["RVB_NODE_PILOT"] != scope():
        return "Scope digest mismatch. Review the changed inputs before updating RVB_NODE_PILOT."
    return None


def authorized(env, instant):
    return inactive_reason(env, instant) is None


def decision(status, reason):
    message = f"### Node pilot — {status}\n\n{reason}\n"
    print(message)
    if os.getenv("GITHUB_STEP_SUMMARY"):
        with open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as out:
            out.write(message)


def api(resource):
    return json.loads(subprocess.check_output(["gh", "api", f"repos/{REPO}/actions/{resource}"], timeout=8))


def attempts():
    # Count started jobs including failures. Skipped watch days consume no pilot slot.
    runs = api(f"workflows/rvb-watch.yml/runs?event=schedule&created={START}..{END}&per_page=100")
    require(runs["total_count"] == len(runs["workflow_runs"]), "Incomplete pilot history")
    require(
        any(str(run["id"]) == os.environ["GITHUB_RUN_ID"] for run in runs["workflow_runs"]),
        "Current watch missing from history",
    )
    seen = []
    for run in runs["workflow_runs"]:
        if str(run["id"]) == os.environ["GITHUB_RUN_ID"]:
            continue
        require(run["status"] == "completed", "Another watch is pending")
        jobs = api(f"runs/{run['id']}/jobs?filter=all&per_page=100")
        require(jobs["total_count"] == len(jobs["jobs"]), "Incomplete job history")
        for job in jobs["jobs"]:
            if job["name"].startswith("Node pilot ") and job["conclusion"] != "skipped":
                require(job["conclusion"] == "success", "Prior Node proof requires review")
                seen.append(job["name"].removeprefix("Node pilot "))
    return seen


def eligible(candidate):
    parts = version(candidate)
    return parts[0] == 26 and parts >= (26, 15, 1)


def choose(plan, seen):
    if plan["watch"]["status"] != "observed" or len(seen) >= LIMIT:
        return None
    node = next(row for row in plan["watch"]["observations"] if row["event"] == "node-lts")
    latest = node["upstream"][-1]
    if node["status"] == "different" and eligible(latest) and latest not in seen:
        if not seen or version(latest) > max(map(version, seen)):
            return latest
    return None


def released(candidate, instant):
    entries = json.loads(fetch(NODE_INDEX))
    latest = max((item["version"].removeprefix("v") for item in entries if item["lts"]), key=version)
    require(eligible(candidate) and latest == candidate, "Unexpected LTS candidate")
    entry = next(item for item in entries if item["version"] == "v" + candidate)
    # Index dates have no time. Wait a full day after the end of release day.
    return (instant.date() - datetime.fromisoformat(entry["date"]).date()).days >= 2


def select():
    reason = inactive_reason(os.environ, now())
    if reason:
        return decision("inactive", reason)
    plan = read("reports/rvb/watch.json")
    require(plan["source"] == os.environ["GITHUB_SHA"] and not plan["dirty"], "Unexpected watch revision")
    seen = attempts()
    if len(seen) >= LIMIT:
        return decision("inactive", f"The budget of {LIMIT} comparisons is exhausted.")
    candidate = choose(plan, seen)
    if not candidate:
        return decision("skipped", "No new eligible Node 26 LTS version.")
    if not released(candidate, now()):
        return decision("skipped", "The release has not met the minimum age.")
    with open(os.environ["GITHUB_OUTPUT"], "a") as out:
        print("version=" + candidate, file=out)
    decision("selected", f"Node {PIN} and {candidate}. See the separate job for the result.")


def audit():
    upstream = fetch("https://raw.githubusercontent.com/nodejs/security-wg/main/vuln/core/index.json")
    require(hashlib.sha256(upstream.encode()).hexdigest() == ADVISORIES, "Reassess changed Node advisories")
    versions = {path.removeprefix("node_modules/"): [v] for path, (v, _) in CLOSURE.items()}
    for name, (v,) in versions.items():
        doc = json.loads(fetch("https://registry.npmjs.org/" + name.replace("/", "%2f")))
        metadata = doc["versions"][v]
        require(
            metadata["name"] == name
            and metadata["license"] == ("ISC" if name == "yaml" else "Apache-2.0")
            and not metadata.get("deprecated")
            and metadata["dist"]["integrity"] == CLOSURE["node_modules/" + name][1],
            "Changed npm metadata",
        )
        require(now() - datetime.fromisoformat(doc["time"][v]) >= timedelta(days=1), "Package too new")
    request = urllib.request.Request(
        "https://registry.npmjs.org/-/npm/v1/security/advisories/bulk",
        data=json.dumps(versions).encode(),
        headers={"Content-Type": "application/json"},
    )
    require(json.loads(fetch(request)) == {}, "npm advisory requires review")


def runtime(work, v):
    name = f"node-v{v}-linux-x64"
    url = f"https://nodejs.org/dist/v{v}/"
    sums = fetch(url + "SHASUMS256.txt")
    (digest,) = [line.split()[0] for line in sums.splitlines() if line.endswith("  " + name + ".tar.xz")]
    reviewed = {PIN: CONTROL, "26.15.1": FIRST}
    if v in reviewed:
        require(digest == reviewed[v], "Changed reviewed Node checksum")
    archive = work / (name + ".tar.xz")
    with urllib.request.build_opener(NoRedirect).open(url + archive.name, timeout=30) as response:
        archive.write_bytes(response.read(60_000_001))
    require(archive.stat().st_size <= 60_000_000 and sha(archive) == digest, "Node archive mismatch")
    with tarfile.open(archive, "r:xz") as tar:
        license_text = tar.extractfile(name + "/LICENSE").read()
        require(hashlib.sha256(license_text).hexdigest() == LICENSES[version(v)[0]], "Node license changed")
        binary = work / v
        binary.write_bytes(tar.extractfile(name + "/bin/node").read())
        binary.chmod(0o555)
    return dict(archive=digest, sha256=sha(binary), version=v)


def sandbox(work, v, row):
    # Only the read-only installation, synthetic inputs and selected runtime are visible.
    args = [
        "docker",
        "run",
        "--rm",
        "--pull=never",
        "--platform=linux/amd64",
        "--network=none",
        "--read-only",
        "--cap-drop=ALL",
        "--security-opt=no-new-privileges",
        "--user=65534:65534",
        "--pids-limit=64",
        "--memory=1g",
        "-v",
        f"{work / v}:/node:ro",
        "-v",
        f"{work / 'proof'}:/proof:ro",
        "-w",
        "/proof",
        IMAGE,
        "sh",
        "-ec",
        """getconf GNU_LIBC_VERSION
/node -p 'JSON.stringify([process.versions.node,process.platform,process.arch,process.versions.modules,process.versions.napi])'
/node tools/parity/rvb/node.mjs wasm "$1"
/node --no-addons tools/parity/rvb/node.mjs wasm "$1" """,
        "proof",
        CLOSURE["node_modules/@anarchitects/governance-cli"][0],
    ]
    row["command"] = [s.replace(str(work), ".") for s in args]
    result = subprocess.run(args, capture_output=True, timeout=40)
    require(result.returncode == 0, "Isolated Node assertions failed")
    libc, info, *backends = result.stdout.decode().splitlines()
    runtime_info = json.loads(info)
    require(libc == "glibc 2.39" and runtime_info[:3] == [v, "linux", "x64"], "Unexpected consumer tuple")
    require(backends == ["wasm", "wasm"], "Unexpected backend")
    row.update(libc=libc, abi=runtime_info[3], napi=runtime_info[4], backends=backends, assertions=scope())


def installation(row, work):
    install = work / "install"
    install.mkdir()
    npm_install(row, install)
    require(row["artifacts"] == CLOSURE, "Unreviewed dependency closure")
    proof = work / "proof"
    proof.mkdir()
    (install / "node_modules").rename(proof / "node_modules")
    shutil.copyfile(install / "package.json", proof / "package.json")
    for path in FIXTURES:
        (proof / path).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(ROOT / path, proof / path)


def stage(row, work, candidate):
    audit()
    installation(row, work)
    row["runtimes"] = {v: runtime(work, v) for v in (PIN, candidate)}
    subprocess.run(["docker", "pull", "--platform=linux/amd64", IMAGE], check=True, timeout=45)


def execute(doc, work, candidate):
    inputs = measure(doc, "acquire", "operational", lambda row: stage(row, work, candidate))
    for label, v in (("consumer", PIN), ("candidate", candidate)):
        if doc["results"][-1]["status"] != "passed" or not authorized(os.environ, now()):
            doc["results"].append(dict(proof="node", baseline=label, status="not-run"))
            continue
        measure(
            doc,
            "node",
            label,
            lambda row: sandbox(work, v, row),
            runtime=inputs["runtimes"][v],
            lock=inputs["lock"],
            image=IMAGE,
        )
    control, change = doc["results"][1:]
    doc["comparison"] = compare(control, change) if change["status"] != "not-run" else "inconclusive"


def run():
    candidate = os.environ["CANDIDATE"]
    doc = report(["node"], metadata_only=True)
    doc.update(pilot=scope(), candidate=candidate, comparison="inconclusive")
    target = ROOT / "reports/rvb/node.json"
    target.parent.mkdir(parents=True, exist_ok=True)
    try:
        require(authorized(os.environ, now()) and not doc["dirty"], "Inactive or changed pilot")
        require(
            platform.machine() == "x86_64"
            and os.getenv("ImageOS") == "ubuntu24"
            and os.getenv("ImageVersion"),
            "Unexpected runner",
        )
        require(released(candidate, now()), "Candidate not mature")
        with tempfile.TemporaryDirectory() as tmp:
            execute(doc, Path(tmp), candidate)
    finally:
        with target.open("x") as f:
            json.dump(doc, f, indent=2)
    require(doc["comparison"] == "passed", "Node pilot needs review")


if __name__ == "__main__":
    {"scope": lambda: print(scope()), "select": select, "run": run}[sys.argv[1]]()
