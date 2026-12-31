"""Small, manual compatibility proofs for Governance #117. Python 3.11+."""

import argparse
import json
import os
import shutil
import sys
import tempfile
from pathlib import Path

from acquisition import isolated_env, npm_install
from baseline import (
    HERE,
    Unavailable,
    compare,
    measure,
    report,
    run,
)
from planning import ALL, BLOCKER, BROAD, ROUTES, SCOPE, compare_blocker, matrix, select
from proofs import (
    blocker,
    compiler,
    host,
    node_consumer,
    rust_consumer,
    stage,
)
from watch import summary, watch


def execute(doc, args, temp):
    proof = args.proof
    if proof == "stage":

        def build(row):
            args.bundle.mkdir(parents=True)
            stage(row, args.bundle)

        measure(doc, proof, "operational", build)
    elif proof == "crates":
        for folder in ("core/rust", "runtime"):
            measure(doc, folder, "consumer", lambda r: rust_consumer(r, temp, folder))
    elif proof == "native":
        measure(doc, proof, "consumer", lambda r: host(r, args.bundle, temp))
    elif proof == "wheel":
        for i, python in enumerate(dict.fromkeys(args.python or [sys.executable])):
            work = temp / str(i)
            work.mkdir()
            measure(doc, proof, "consumer", lambda r: host(r, args.bundle, work, python))
        if len({r.get("wheel") for r in doc["results"] if "wheel" in r}) > 1:
            doc["comparison"] = "inconclusive"
    elif proof == "node":
        install = measure(doc, "npm-install", "consumer", lambda r: npm_install(r, temp))
        nodes = [Path(shutil.which("node") or "node"), *args.node]
        for index, node in enumerate(dict.fromkeys(nodes)):
            if install["status"] != "passed":
                doc["results"].append(dict(proof=proof, status="not-run", reason="install unavailable"))
                continue
            measure(
                doc,
                proof,
                "candidate" if index else "consumer",
                lambda r: node_consumer(r, temp, node),
                lock=install["lock"],
                artifacts=install["artifacts"],
            )
        if args.dogfood and install["status"] == "passed":

            def demo(row):
                (temp / "results.json").write_text(json.dumps(doc))
                row["assessment"] = json.loads(
                    run(row, temp, "node", HERE / "dogfood.mjs", env=isolated_env(temp))
                )

            measure(doc, "dogfood", "example", demo)
    elif proof == "blocker":
        doc["blocker"] = BLOCKER
        nodes = [Path(shutil.which("node") or "missing"), *args.node]
        comparisons = []
        for index, node in enumerate(dict.fromkeys(nodes)):
            for kind in ("historical", "candidate"):
                work = temp / str(index) / kind
                work.mkdir(parents=True)
                measure(
                    doc,
                    proof,
                    kind,
                    lambda row: blocker(row, work, node, args.control_archive),
                    pinnedNode=index == 0,
                )
            outcome = compare_blocker(*doc["results"][-2:])
            doc["results"][-1]["comparison"] = outcome
            comparisons.append(outcome)
        doc["comparison"] = next((v for v in comparisons if v != "resolved in tested scope"), comparisons[0])
    else:
        control = Path(shutil.which("cargo") or "missing").parent
        for kind, path in (("operational", control), ("candidate", args.candidate_bin)):
            work = temp / kind
            work.mkdir()

            def check(row):
                if not path or not path.exists():
                    raise Unavailable("Missing toolchain")
                compiler(row, work, path)

            measure(doc, proof, kind, check)
        doc["comparison"] = compare(*doc["results"])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("proof", choices=["plan", "stage", *sorted(ALL)])
    parser.add_argument(
        "--watch", action="store_true", help="Compare nx-rust, Node LTS and Rust stable metadata with pins"
    )
    parser.add_argument("--event", choices=sorted(BROAD | ROUTES.keys()), action="append")
    parser.add_argument("--changed", action="append", default=[])
    parser.add_argument("--scope", choices=SCOPE)
    parser.add_argument("--bundle", type=Path)
    parser.add_argument("--python", type=Path, action="append")
    parser.add_argument("--node", type=Path, action="append", default=[])
    parser.add_argument("--candidate-bin", type=Path)
    parser.add_argument("--control-archive", type=Path)
    parser.add_argument("--dogfood", action="store_true")
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    if args.watch and (args.proof != "plan" or args.event != ["daily"] or args.scope or args.changed):
        parser.error("--watch requires an unscoped plan --event daily")
    if args.proof in ("stage", "native", "wheel") and not args.bundle:
        parser.error("--bundle is required")
    if args.proof == "blocker" and not args.control_archive:
        parser.error("Pass the published 0.0.4 tarball as --control-archive")
    if args.proof == "compiler" and not args.candidate_bin:
        parser.error("Pass --candidate-bin containing the candidate rustc and cargo")
    if args.node:
        args.node = [p.absolute() for p in args.node]
    if args.python:
        args.python = [p.absolute() for p in args.python]
    if args.candidate_bin:
        args.candidate_bin = args.candidate_bin.absolute()
    if args.bundle:
        args.bundle = args.bundle.absolute()
    if args.output and args.output.exists():
        parser.error("Choose a fresh output path to preserve prior results")
    selection = [args.proof]
    if args.proof == "plan" or args.event or args.scope or args.changed:
        selection = select(args.event or [], args.scope, args.changed)
    doc = report(selection, metadata_only=args.watch)
    if args.proof == "plan":
        doc["matrix"] = matrix()
        if args.watch:
            doc["watch"] = watch()
            doc["selection"] = sorted({p for r in doc["watch"]["observations"] for p in r["proofs"]})
            if os.getenv("GITHUB_STEP_SUMMARY"):
                with open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as f:
                    f.write(summary(doc["watch"]))
        doc["results"] = [dict(proof=p, status="not-run") for p in doc["selection"]]
    elif args.proof not in doc["selection"]:
        parser.error("Proof outside selection. Inspect plan first.")
    else:
        with tempfile.TemporaryDirectory(prefix="rvb-") as temp:
            execute(doc, args, Path(temp))
    executed = {r["proof"] for r in doc["results"]}
    if args.proof == "crates":
        executed.add("crates")
    doc["results"].extend(dict(proof=p, status="not-run") for p in doc["selection"] if p not in executed)
    data = json.dumps(doc, indent=2) + "\n"
    if args.output:
        args.output.parent.mkdir(exist_ok=True, parents=True)
        with args.output.open("x", encoding="utf-8") as f:
            f.write(data)
    else:
        print(data)
    if doc.get("watch", {}).get("status") == "inconclusive":
        return 1
    if args.proof == "blocker":
        # The historical graph must fail for the exact #791 reason.
        return 0 if doc["comparison"] == "resolved in tested scope" else 1
    if args.proof != "plan" and (
        not doc["results"]
        or any(r["status"] != "passed" for r in doc["results"] if r["proof"] in executed)
        or doc.get("comparison") in {"inconclusive", "regression detected"}
    ):
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
