"""Public metadata only. Observations can suggest existing proofs, never supply their inputs."""

import json
import re
from http.client import HTTPException

import tomllib
from acquisition import NODE_INDEX, fetch, version
from baseline import DEV, PIN, RUST, identity, require
from planning import BLOCKER, select

FEEDS = {
    "nx-rust": "https://registry.npmjs.org/@anarchitects%2fnx-rust/latest",
    "node-lts": NODE_INDEX,
    "compiler": "https://static.rust-lang.org/dist/channel-rust-stable.toml",
}


def observe(event, body):
    if event == "nx-rust":
        item = json.loads(body)
        require(item["name"] == BLOCKER["dependency"], "Unexpected registry identity")
        integrity = item["dist"]["integrity"]
        require(re.fullmatch(r"sha512-[A-Za-z0-9+/]{86}==", integrity), "Missing npm integrity")
        return (
            DEV["devDependencies"][item["name"]],
            [item["version"]],
            dict(issue=BLOCKER["issue"], integrity=integrity),
        )
    if event == "compiler":
        stable = tomllib.loads(body)["pkg"]["rust"]["version"].split()[0]
        return RUST, [stable], {}
    # Observe the pinned line and newest LTS, including fixes to the older line.
    lts = [row["version"].removeprefix("v") for row in json.loads(body) if row["lts"]]
    pinned = max((v for v in lts if version(v)[0] == version(PIN)[0]), key=version)
    return PIN, sorted({pinned, max(lts, key=version)}, key=version), {}


def watch():
    observations = []
    for event, url in FEEDS.items():
        row = dict(event=event, registry=url, proofs=[])
        observations.append(row)
        try:
            pin, upstream, details = observe(event, fetch(url))
            versions = [version(v) for v in upstream]
            status = "current" if upstream == [pin] else "different"
            if versions[0] < version(pin):
                status = "inconclusive"
            row.update(status=status, pinned=pin, upstream=upstream, **details)
            if status != "current":
                row["proofs"] = select([event])
        except (
            OSError,
            HTTPException,
            ValueError,
            TypeError,
            KeyError,
            IndexError,
            AttributeError,
            RecursionError,
        ):
            # Keep partial observations and never echo untrusted errors to the runner.
            row.update(status="inconclusive", proofs=select([event]))
        row["id"] = identity(row)
    return dict(
        status="inconclusive" if any(r["status"] == "inconclusive" for r in observations) else "observed",
        observations=observations,
    )


def summary(result):
    lines = [
        "## RVB metadata only",
        "",
        "This plan records observations only. See the separate Node pilot job for any execution.",
        "",
        "| Feed | Pin | Observed | Status | Suggested checks |",
        "| --- | --- | --- | --- | --- |",
    ]
    for row in result["observations"]:
        upstream = ", ".join(row.get("upstream", [])) or "unknown"
        proofs = ", ".join(row["proofs"]) or "none"
        lines.append(
            f"| {row['event']} | {row.get('pinned', 'unknown')} | {upstream} | {row['status']} | {proofs} |"
        )
    return "\n".join(lines) + "\n"
