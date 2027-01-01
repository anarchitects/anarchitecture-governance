# Governance for Bitol artifacts

Use this Rust library to check declared teams, resolve product ports against
trusted contract versions and assess changes to a field your consumer uses.
It reads host-supplied JSON for ODCS `DataContract` v3.2.0 and ODPS
`DataProduct` v1.1.0. Your application chooses the documents, revisions and pins.

## Check a declared team

**0.0.1 preview.** The library builds from source with Rust and Cargo
1.100.1 and the standard library. The preview was tested on macOS ARM64.
It performs no file access, network requests or writes.

Once 0.0.1 is available on crates.io, run `cargo new --bin bitol-demo`,
enter `bitol-demo` and replace
the dependencies section of `Cargo.toml` with the following.

```toml
[dependencies]
anarchitects-governance-bitol = "=0.0.1"
```

Cargo installs Governance Core 0.0.3. You need no CLI, Node.js, Modeling
runtime or Method Pack download. Put this example in `src/main.rs`.

```rust
use anarchitects_governance_bitol::{Artifact, Snapshot, assess};

fn main() {
    let contract = Artifact {
        bytes: br#"{"apiVersion":"v3.2.0","kind":"DataContract","id":"orders","version":"1.0.0","team":{"name":"Sales"}}"#,
        sha256: "f11b0cf88fa4898f36b877daee0c7a24ba33a02b724ff9b075ec3517d0ec48fb",
        pack_id: "foundation-odcs",
        pack_version: "1.0.0",
        pack_contract_version: "1",
    };
    let snapshot = Snapshot {
        workspace_id: "sales",
        source_id: "catalog",
        revision: "snapshot-1",
        observed_at: "2027-01-01T10:00:00Z",
        artifacts: &[contract],
    };
    let report = assess(&snapshot, "2027-01-01T11:00:00Z").unwrap();
    let extensions = &report["assessments"][0]["assessment"]["extensions"];
    let result = &extensions["bitol:artifact"]["data"]["results"][0];
    println!("{} {}", result["nodeId"].as_str().unwrap(), result["outcome"].as_str().unwrap());
}
```

Run `cargo run --quiet`. Expect `odcs:orders passed` because the document
declares the Sales team. Change Sales to Finance without changing the pin
and the assessment stops with `Artifact SHA-256 mismatch`. A correctly
pinned document without a team produces a report with a `failed` outcome.
Handle assessment errors and inspect policy outcomes separately.

The pack coordinates identify the intended profile. This example checks
only team presence. The optional [Orchard guide](https://github.com/anarchitects/anarchitecture-governance/blob/main/docs/bitol-orchard.md)
shows how a host can also validate and compare models using the published
Method Packs. It explains the harvest and dispatch examples below.

## Supply a snapshot

Call `assess(&snapshot, as_of)`. The host selects the workspace ID, source ID,
immutable catalog revision, observation time and artifacts. Each `Artifact`
pairs the original bytes with a trusted lowercase SHA-256 digest and a Method
Pack reference (ID, exact SemVer and numeric contract version). Authenticate
these inputs independently. The digest covers whitespace and line endings.
A changed document needs a new pin. A revision label alone cannot authenticate
its contents.

The adapter requires a nonblank document ID and version, even though ODPS
allows an omitted version. It accepts only the kind and API version pairs
above. Keep one revision per standard and ID in a workspace. Duplicate IDs,
a digest mismatch, malformed pins, unsupported inputs or an observation
after the assessment instant stop the assessment. Both times require RFC 3339
offsets. The adapter ignores embedded validation claims.

The adapter maps a nonblank `team.name` to declared team metadata. It grants
no approval or business authority. The extension selects
`declared-team@1.0.0`, which uses Core's `ownership-presence` rule.
Read `assessments[0].assessment.extensions["bitol:artifact"].data` for the
validator and rule pack versions, policy, scope, assessment time and results.
Match each result to its workspace node, evidence ID and optional finding ID.
The node's version 1 extension retains the exact subject and pack pins.
A new assessment evaluates the supplied bytes again.

## Check output contracts

The Orchard policies use the same inputs and Core assessment.
Each opt-in function adds a version 1 extension alongside `bitol:artifact`.
Read its `data.results` for policy outcomes. Core's `covered` status describes
document evidence only.

Call `assess_references(&snapshot, &pins, as_of)` with a trusted
`BTreeMap::from([("orchard-harvest", "2.0.1")])`. The original rule checks
the observed version against this host requirement only. The [ODPS v1.1.0
port definitions](https://github.com/bitol-io/open-data-product-standard/blob/04995037fc003ead1da27f65a40a09eb0664b591/docs/product-information.md)
make the input or output version the declared contract version too.
The original harvest port declares **1.0.0**. Its host pin and observed
**2.0.1** agree, but its declaration conflicts with the pin.

`bitol:references` applies `exact-output-contract@1.0.0`. It requires an exact
SemVer pin for each referenced contract. A missing ID, dangling ID in this
snapshot or version mismatch fails. An existing target without a pin or a
product without outputs is `unverified`. An invalid pin, duplicate port key
or inventory without products returns an error. Results are ordered by product
node ID, port name and port version. Follow `nodeId` and `contractNodeId` to
the product and contract evidence in the assessed workspace.

Call `assess_dependencies(&snapshot, &pins, as_of)` for that additional
check. `bitol:dependencies` applies `declared-contracts@1.0.0` to inputs,
outputs and output `inputContracts`. Compare `declaredVersion`,
`expectedVersion` and `actualVersion` separately. No version normalization
or range matching occurs. A pin requires the artifact in this inventory.
An absent pinned target is dangling. An absent unpinned external target
is unverified. Missing declarations or pins cannot pass. Each output
dependency requires exactly one input on that product with matching
contract ID and version. This is a Governance policy. Interchange alone
cannot identify a supplier by product or port name.

## Check a contract revision

Call `assess_compatibility(&baseline, &candidate, &field, as_of)` with two
distinct revisions of the same source. Select a `Field` by `contract_id`,
`object` and `property`. Both snapshots must contain the selected contract.
The host chooses the direction. Each snapshot is assessed separately.
The candidate report's `bitol:compatibility` extension includes the original
subject and evidence, candidate pins, selected names and both declarations.

`retain-scalar-field@1.0.0` checks one consumer requirement. In the example,
`harvest.kilograms` must retain the logical type `number` from contract 2.0.1.

| Candidate evidence                                     | Outcome        |
| ------------------------------------------------------ | -------------- |
| 2.1.0 adds `orchard` and keeps `kilograms` as `number` | `compatible`   |
| 3.0.0 changes `kilograms` to `string`                  | `incompatible` |
| An explicit list omits the selected object or field    | `incompatible` |
| Missing schema, property list, type or baseline field  | `unverified`   |
| Complex or unknown type, or different Method Pack pins | `unsupported`  |

The policy compares exact scalar declarations (`string`, `boolean`, `integer`,
`number`, `date`, `time`, `timestamp`). Blank or ambiguous selected names
stop evaluation. It does not infer a rename, coerce types or derive compatibility
from version numbers. A compatible result covers only the selected declaration.

## Coverage and sources

Coverage is partial. Complete Modeling coverage applies only to the selected
definitions. The library does no general interchange import, lossless round
trip, external discovery, identity authentication, operational measurement or
business data enforcement. It does not evaluate arbitrary nested fields,
legacy team arrays, management ports, SBOM, views or custom extensions.
Official JSON Schema validation is a separate check. See the upstream
[ODCS](https://github.com/anarchitects/anarchitecture-modeling/blob/method-pack-odcs%400.0.1/docs/proofs/odcs-pack-readiness.md)
and [ODPS](https://github.com/anarchitects/anarchitecture-modeling/blob/method-pack-odps%400.0.1/docs/proofs/odps-pack-readiness.md)
schema checks. A successful schema check cannot prove semantics or resolution.

Harvest keeps synthetic pins. Its `number` field
is outside the published pack's `integer` and `string` subset, and it omits
physical types and requiredness. See [Modeling #344](https://github.com/anarchitects/anarchitecture-modeling/issues/344).
The product lacks a team and owner. Orchard neither fabricates missing
metadata nor converts weights to integers. A declared team alone does not
satisfy the ODPS pack's owner requirement.

The reference versions are released Bitol
[ODCS v3.2.0](https://github.com/bitol-io/open-data-contract-standard/releases/tag/v3.2.0)
and [ODPS v1.1.0](https://github.com/bitol-io/open-data-product-standard/releases/tag/v1.1.0).
The upstream [contract schema](https://github.com/bitol-io/open-data-contract-standard/blob/f0bdad95346905d500be5ef4b2c2d9b1d95223b7/schema/odcs-json-schema-v3.2.0.json)
and [product schema](https://github.com/bitol-io/open-data-product-standard/blob/04995037fc003ead1da27f65a40a09eb0664b591/schema/odps-json-schema-v1.1.0.json)
are distributed upstream under Apache-2.0. Neither schema is bundled.
This example makes no claim of certification or endorsement.

- Bitol (2025). [Open Data Contract Standard (ODCS)](https://github.com/bitol-io/open-data-contract-standard#citation). LF AI & Data Foundation. Implemented subset of v3.2.0.
- Bitol (2025). [Open Data Product Standard (ODPS)](https://github.com/bitol-io/open-data-product-standard#citation). LF AI & Data Foundation. Implemented subset of v1.1.0.

## License and support

This is the first standalone release. Keep your existing checks until you
verify the results on your own documents. Review the changelog before
changing the exact pin. To roll back, restore your application's previous
manifest and lockfile. The package includes the Apache-2.0 LICENSE and NOTICE.
See the [source and changelog](https://github.com/anarchitects/anarchitecture-governance/tree/main/packages/governance/bitol),
[report an issue](https://github.com/anarchitects/anarchitecture-governance/issues)
or [report a security concern privately](https://github.com/anarchitects/anarchitecture-governance/blob/main/SECURITY.md).
