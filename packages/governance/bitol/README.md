# Bitol artifacts in a Governance workspace

This unpublished Rust library assesses pinned catalog revisions with
Governance Core 0.0.3. It reads JSON bytes supplied by a host. It does no
file discovery, network access, model editing or enforcement.

## Run the example

With the [workspace prerequisites](../../../README.md#verify-the-workspace)
and locked Cargo dependencies available, run the Nx suite or print individual
examples with Cargo at the workspace root.

```sh
NX_NO_CLOUD=true yarn nx run governance-bitol-rust:test
cargo test --frozen -p anarchitects-governance-bitol --test projection -- --nocapture
cargo test --frozen -p anarchitects-governance-bitol --test policies -- --nocapture
```

The [example](tests/projection.rs) selects two original synthetic documents.
Both documents have source
evidence, so the [composed report](../../../docs/adr/0001-composed-assessment-subjects.md)
says `covered`. Only the contract declares a team.

| Document                                        | Standard and artifact version | Declared team policy              |
| ----------------------------------------------- | ----------------------------- | --------------------------------- |
| [Harvest weights](tests/fixtures/contract.json) | ODCS v3.2.0, artifact 2.0.1   | Passed for `odcs:orchard-harvest` |
| [Daily yield](tests/fixtures/product.json)      | ODPS v1.1.0, artifact 1.4.0   | Failed for `odps:orchard-yield`   |

## Supply a snapshot

Call `assess(&snapshot, as_of)`. The host selects the workspace ID, source ID,
immutable catalog revision, observation time and artifacts. Each `Artifact`
pairs the original bytes with a trusted lowercase SHA-256 digest and a Method
Pack reference (ID, exact SemVer and numeric contract version). Authenticate
these inputs independently. The digest covers whitespace and line endings.
A changed document needs a new pin. A revision label alone cannot authenticate
its contents. The two example pack references are synthetic.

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

The [policy examples](tests/policies.rs) use the same inputs and Core assessment.
Each opt-in function adds a version 1 extension alongside `bitol:artifact`.
Read its `data.results` for policy outcomes. Core's `covered` status describes
document evidence only.

Call `assess_references(&snapshot, &pins, as_of)` with a trusted
`BTreeMap::from([("orchard-harvest", "2.0.1")])`. ODPS identifies an output
port by name and version and links it to a contract by `contractId`. The host
supplies the required ODCS version separately. In the example, port `harvest`
at **1.0.0** resolves to contract `orchard-harvest` at **2.0.1**.

`bitol:references` applies `exact-output-contract@1.0.0`. It requires an exact
SemVer pin for each referenced contract. A missing ID, dangling ID in this
snapshot or version mismatch fails. An existing target without a pin or a
product without outputs is `unverified`. An invalid pin, duplicate port key
or inventory without products returns an error. Results are ordered by product
node ID, port name and port version. Follow `nodeId` and `contractNodeId` to
the product and contract evidence in the assessed workspace.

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
| 2.1.0 changes `kilograms` to `string`                  | `incompatible` |
| An explicit list omits the selected object or field    | `incompatible` |
| Missing schema, property list, type or baseline field  | `unverified`   |
| Complex or unknown type, or different Method Pack pins | `unsupported`  |

The policy compares exact scalar declarations (`string`, `boolean`, `integer`,
`number`, `date`, `time`, `timestamp`). Blank or ambiguous selected names
stop evaluation. It does not infer a rename, coerce types or derive compatibility
from version numbers. A compatible result covers only the selected declaration.

## Coverage and sources

Coverage is partial. Schema and Method Pack validation remain `unsupported`.
The checks omit input ports, external catalogs, nested field traversal,
constraints, physical types and data quality. Modeling owns semantic comparison.
Legacy team arrays are outside this projection.

The reference versions are released Bitol
[ODCS v3.2.0](https://github.com/bitol-io/open-data-contract-standard/releases/tag/v3.2.0)
and [ODPS v1.1.0](https://github.com/bitol-io/open-data-product-standard/releases/tag/v1.1.0).
The upstream [contract schema](https://github.com/bitol-io/open-data-contract-standard/blob/f0bdad95346905d500be5ef4b2c2d9b1d95223b7/schema/odcs-json-schema-v3.2.0.json)
and [product schema](https://github.com/bitol-io/open-data-product-standard/blob/04995037fc003ead1da27f65a40a09eb0664b591/schema/odps-json-schema-v1.1.0.json)
are distributed upstream under Apache-2.0. Neither schema is bundled.
This example makes no claim of certification or endorsement.
