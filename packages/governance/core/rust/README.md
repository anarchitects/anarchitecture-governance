# Anarchitects Governance Core for Rust

This crate normalizes adapter-supplied workspace data using the
published Governance Core 0.4.4 contract. It evaluates the eight built-in rules
and builds signals, measurements, health, assessments, snapshots and AI handoffs. The TypeScript package supplies the full Governance Core API.

## Quick start

This guide covers 0.0.2. If [crates.io](https://crates.io/crates/anarchitects-governance-core/versions)
still lists only 0.0.1, use `=0.0.1` for the single-workspace example.
The composition example requires 0.0.2.

Use Rust and Cargo 1.100.1 with edition 2024. The example was tested on
macOS ARM64. This is a Rust library with no Node or Nx requirement.
Run `cargo new governance-example`, then `cd governance-example`. Replace
the empty dependencies section in `Cargo.toml` with this crates.io pin.
The example uses `serde_json` to construct the adapter input.

```toml
[dependencies]
anarchitects-governance-core = "=0.0.2"
serde_json = "1"
```

Replace `src/main.rs` with the following code.

```rust
use anarchitects_governance_core::{assessment::assessment_artifacts, normalize_workspace};
use serde_json::json;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let envelope = json!({
        "extensionId": "dbt:catalog",
        "contractVersion": "1",
        "data": {"columns": ["amount", "currency"]}
    });
    let workspace = normalize_workspace(&json!({
        "workspaceId": "shop",
        "nodes": [{"id": "orders", "extensions": {"dbt:catalog": envelope}}],
        "relations": [{"sourceNodeId": "orders", "targetNodeId": "warehouse"}]
    }))?;

    assert_eq!(workspace.nodes[0].kind, "unknown");
    assert_eq!(workspace.nodes[0].provenance.extensions.as_ref().unwrap()["dbt:catalog"], envelope);
    assert_eq!(workspace.relations[0].id, "canonical:orders->warehouse:unknown:0");
    let artifacts = assessment_artifacts(&json!({
        "workspace": workspace,
        "profile": {
            "name": "shop-policy", "layers": [], "allowedDomainDependencies": {},
            "ownership": {"required": true}, "metrics": {},
            "health": {"statusThresholds": {"goodMinScore": 85, "warningMinScore": 70}}
        }
    }))?;
    let findings = artifacts["violations"].as_array().unwrap();
    assert_eq!(findings[0]["ruleId"], "ownership-presence");
    assert_eq!(findings[1]["ruleId"], "documentation-gap");
    assert_eq!(artifacts["assessment"]["health"]["score"], 67);
    assert_eq!(artifacts["measurements"].as_array().unwrap().len(), 6);
    println!("{} findings", findings.len());
    Ok(())
}
```

Run `cargo run`. The program prints `2 findings`.

## Using the API

Normalization retains dangling references and
preserves the first position of a repeated ID with its last value. Optional
wire fields use `Option<Value>` to distinguish an omitted field from an explicit
JSON null. Diagnostics carry the original reference data. To read a declared
reference, deserialize it as `GovernanceRuntimeReference`. Pass digest-bound
evidence as its original text or bytes inside the payload.

Use `assessment::assessment_artifacts` with a canonical `workspace` or a
`workspaceAdapterResult`. Pass `graphSnapshot.extractedAt` and `asOf` as UTC
timestamps for reproducible signal IDs and exception lifecycle evaluation.
`policy::evaluate_policies` and `policy::evaluate_builtin_pack` expose the
released policy and registered-pack ownership applicability, respectively.
The assessment includes active findings, suppressed and reactivated findings,
signals, measurements, recommendations and health. Inspect findings and
measurement metadata when evaluating missing evidence. The `snapshot` module
builds and compares metric snapshots. The `handoff` module scopes root-cause,
drift and scorecard requests and packages caller-supplied analysis.

See the [crate API](https://docs.rs/anarchitects-governance-core/0.0.2/anarchitects_governance_core/).
The library operates on supplied data. Your host discovers workspaces and
runs extension callbacks.

## Choosing an assessment subject

Version 0.0.2 adds `composition::assess_subject` for assessments across
independent inventories. The single-workspace quick start above still works.

For one workspace, pass your existing request with `workspace` or
`workspaceAdapterResult`. Both functions return the same artifacts and errors.
For several independently sourced inventories, pass only `environment`. Give
it a version of 1, an ID, an explicit RFC 3339 `asOf` timestamp and three arrays.

- Each entry in `inventories` carries a canonical `workspace`, `sourceId`,
  `revision` and `authority`. Include a `profile` to run local policy and health.
- Each entry in `links` carries an ID, kind, the same three provenance fields
  and qualified `from` and `to` references. Use `workspaceId` with exactly one
  of `nodeId` or `relationId`.
- Each entry in `requirements` carries an ID, a qualified `reference`,
  `capabilityId`, optional exact capability `version` and `evidenceId`.

Save the
[synthetic inventory example](https://raw.githubusercontent.com/anarchitects/anarchitecture-governance/7789ff76b2efff0bd6b140b87ed8a35b2a51dfeb/packages/governance/core/rust/tests/fixtures/composed-assessment.json)
as `composed-assessment.json` beside your application's `Cargo.toml`.
Use the program below in place of the quick start and run `cargo run`
from that directory. The assertions check both complete and missing evidence.

```rust
use anarchitects_governance_core::composition::assess_subject;
use serde_json::Value;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let data = std::fs::read("composed-assessment.json")?;
    let mut request: Value = serde_json::from_slice(&data)?;
    let report = assess_subject(&request)?;
    assert_eq!(report["status"], "covered");
    assert_eq!(report["assessments"][0]["workspaceId"], "implementation");

    request["environment"]["inventories"][2]["workspace"]["nodes"][0]["evidence"] = Value::Null;
    let incomplete = assess_subject(&request)?;
    assert_eq!(incomplete["status"], "unverified");
    assert_eq!(incomplete["coverage"][0]["gaps"][0], "missing-evidence");
    Ok(())
}
```

Read `diagnostics` first for an `invalid` subject. For valid inputs inspect
`coverage` and each workspace's `assessment` separately. Empty requirements
yield `not-assessed`. Complete coverage says only that the requested records
are present. Composition leaves conformance, freshness and approval decisions open.

## Checking architecture expectations (unreleased preview)

The development version adds `architecture::assess` for individual checks
and `architecture::reconcile` for a snapshot of coverage and findings. The
published 0.0.2 crate supports composition only. Supply a version 1 environment
and a separate [architecture plan](https://github.com/anarchitects/anarchitecture-governance/blob/main/docs/architecture-contracts.md).
The plan identifies which links compete for a realization and which approved
constraints to check. You can use any source that supplies these records.

With a build containing the preview, save the
[generation example](https://raw.githubusercontent.com/anarchitects/anarchitecture-governance/main/packages/governance/core/rust/tests/fixtures/generation.json)
as `generation.json` beside your application's `Cargo.toml`. Use the same
prerequisites and `serde_json` dependency as the quick start.

```rust
use anarchitects_governance_core::architecture::{
    baseline_snapshot, compare_baselines, propose_remediation, reconcile,
};
use serde_json::{Value, json};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let data = std::fs::read("generation.json")?;
    let example: Value = serde_json::from_slice(&data)?;
    let mut request = json!({"environment": example["environment"]});
    let report = reconcile(&request, &example["plan"])?;
    assert_eq!(report["mappings"][0]["status"], "unverified");
    assert_eq!(report["mappings"][1]["selected"]["id"], "delivery");
    let outcomes = report["outcomes"].as_array().unwrap();
    assert_eq!(outcomes.len(), 5);
    assert!(outcomes.iter().all(|o| o["status"] == "satisfied"));
    assert_eq!(report["coverage"]["verification"]["verified"], 5);

    let pins = json!({
        "baseline": {"id":"engine-policy", "revision":"policy-3", "approvalId":"review-7",
                     "environmentId":"generation", "ruleVersion":"1"},
        "extensions": {}
    });
    let before = baseline_snapshot(&request, &example["plan"], &pins)?;

    // Replace a configured extension with a direct dependency.
    request["environment"]["asOf"] = json!("2026-01-03T00:00:00Z");
    let implementation = &mut request["environment"]["inventories"][1]["workspace"];
    implementation["relations"][2]["kind"] = json!("dependency");
    let changed = reconcile(&request, &example["plan"])?;
    let finding = &changed["findings"][0];
    assert_eq!(finding["category"], "forbidden-dependency");
    assert_eq!(finding["relations"][0]["relationId"], "method-pack");
    let after = baseline_snapshot(&request, &example["plan"], &pins)?;
    let drift = compare_baselines(&before, &after)?;
    assert_eq!(drift["status"], "changed");
    assert!(drift["changes"].as_array().unwrap().iter()
        .any(|change| change["transition"] == "unexpected-dependency"));

    let advice = propose_remediation(&changed, &json!({"version":1}))?;
    assert_eq!(advice["mode"], "advisory");
    let proposal = &advice["proposals"][0];
    assert_eq!(proposal["hypothesis"]["relation"]["relationId"], "method-pack");
    assert_eq!(advice["steps"][0]["kind"], "review");
    assert_eq!(advice["steps"][1]["findingIds"], json!([finding["id"]]));
    Ok(())
}
```

The engine uses a generic contract. Configuring two extension packages leaves
both dependency restrictions satisfied. The direct dependency produces a
violation linked to the observed edge. A separate inferred mapping remains
unverified. Check each outcome directly. An empty findings list alone cannot
establish compliance.

Use the development build for [baseline comparison](https://github.com/anarchitects/anarchitecture-governance/blob/main/docs/architecture-contracts.md#architecture-baseline-drift).
Supply the reviewed baseline reference and exact extension versions for each
observation. The example changes one synthetic edge to isolate its impact.
For a new build, update the source revision, reviewed links and evidence pins
to match the artifacts you actually collected. Inspect `status` before using
an empty change list. A failed read or lost verification gives `incomplete`.
Snapshots include the input inventories and profiles. Keep them within the
same access boundary as their sources.

For [remediation proposals](https://github.com/anarchitects/anarchitecture-governance/blob/main/docs/architecture-contracts.md#remediation-proposals),
pass a complete reconciliation report. A single observation is sufficient.
The development API groups violations of the same observed edge for review.
Inspect `unknowns` and `diagnostics` before using the suggested order.
The caller supplies any ownership, impact, ranking or dependency information.
Core leaves decisions and execution to people.

## Troubleshooting

If Cargo rejects the edition, check `rustc --version` and `cargo --version`.
Use the hyphenated package name in the manifest and underscores in Rust
imports. If the example gives different findings, check the pinned version
with `cargo tree` and report a minimal input in the
[Governance support tracker](https://github.com/anarchitects/anarchitecture-governance/issues).
Follow the [security policy](https://github.com/anarchitects/anarchitecture-governance/blob/main/SECURITY.md)
for sensitive reports. Check the [crate versions](https://crates.io/crates/anarchitects-governance-core/versions)
before changing your dependency pin. Retain the previous manifest and lockfile for rollback.

The archive includes the Apache-2.0 license and attribution in `LICENSE` and `NOTICE`.
