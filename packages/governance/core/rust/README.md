# Anarchitects Governance Core for Rust

This crate normalizes adapter-supplied workspace data using the
published Governance Core 0.4.4 contract. It evaluates the eight built-in rules
and builds signals, measurements, health, assessments, snapshots and AI handoffs. The TypeScript package supplies the full Governance Core API.

## Quick start

Use Rust and Cargo 1.100.1 with edition 2024. The example was tested on
macOS ARM64. This is a Rust library with no Node or Nx requirement.
Run `cargo new governance-example`, then `cd governance-example`. Replace
the empty dependencies section in `Cargo.toml` with this crates.io pin.
The example uses `serde_json` to construct the adapter input.

```toml
[dependencies]
anarchitects-governance-core = "=0.0.1"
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

See the [crate API](https://docs.rs/anarchitects-governance-core/0.0.1/anarchitects_governance_core/).
The library operates on supplied data. Your host discovers workspaces and
runs extension callbacks.

## Troubleshooting

If Cargo rejects the edition, check `rustc --version` and `cargo --version`.
Use the hyphenated package name in the manifest and underscores in Rust
imports. If the example gives different findings, check the pinned version
with `cargo tree` and report a minimal input in the
[Core support tracker](https://github.com/anarchitects/anarchitecture-community/issues).

The archive includes the Apache-2.0 license and attribution in `LICENSE` and `NOTICE`.
