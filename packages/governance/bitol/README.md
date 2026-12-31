# Bitol artifacts in a Governance workspace

This unpublished Rust library assesses pinned catalog revisions with
Governance Core 0.0.3. It reads JSON bytes supplied by a host. It does no
file discovery, network access, model editing or enforcement.

## Run the example

Choose the [published Method Packs](#run-with-the-published-method-packs)
to trace a Dispatch input to the Sales output and an independent contract.
The original harvest scenarios below run without external files.

Run [Orchard](examples/orchard/main.rs) from the workspace root with the
[workspace prerequisites](../../../README.md#verify-the-workspace) and
locked Cargo dependencies available. The first command prints a summary.
The second prints the evidence. The Nx suite tests the same scenarios.

```sh
cargo run --frozen --quiet -p anarchitects-governance-bitol --example orchard
cargo run --frozen --quiet -p anarchitects-governance-bitol --example orchard -- --json
NX_NO_CLOUD=true yarn nx run governance-bitol-rust:test
```

One product points to one contract in the `orchard` workspace. The host
selects four snapshots of the same catalog and supplies a required contract
version for each. Both candidate revisions are compared with `snapshot-5`.

| Catalog revision                                   | Model structure           | Output contract check                         | Consumer of `harvest.kilograms` |
| -------------------------------------------------- | ------------------------- | --------------------------------------------- | ------------------------------- |
| `snapshot-5`                                       | Valid                     | Resolves at 2.0.1                             | Baseline requires `number`      |
| `no-contract`                                      | `model.missing-reference` | `dangling-contract`                           | No contract to compare          |
| [`added-field`](tests/fixtures/added-field.json)   | Valid                     | `version-mismatch` at 2.1.0 against pin 2.0.1 | Compatible, still `number`      |
| [`changed-type`](tests/fixtures/changed-type.json) | Valid                     | Resolves at the new pin 3.0.0                 | Incompatible, now `string`      |

The failures are intentional. A successful run means the assessments ran.
In the JSON, inspect `structure.diagnostics`, `references.results` and
`compatibility.results` for the diagnostic, expected and actual versions,
and the before and after declarations. Follow each `nodeId` to
`artifacts.results` for the document digest and pack pins.

The [baseline](tests/projection.rs) uses two original synthetic documents.
Both have source evidence, so the
[composed report](../../../docs/adr/0001-composed-assessment-subjects.md)
says `covered`. Only the contract declares a team.

| Document                                        | Standard and artifact version | Declared team policy              |
| ----------------------------------------------- | ----------------------------- | --------------------------------- |
| [Harvest weights](tests/fixtures/contract.json) | ODCS v3.2.0, artifact 2.0.1   | Passed for `odcs:orchard-harvest` |
| [Daily yield](tests/fixtures/product.json)      | ODPS v1.1.0, artifact 1.4.0   | Failed for `odps:orchard-yield`   |

### What runs where

The example calls the public Rust APIs in this checkout. It needs no
Blueprint project, sibling checkout or installed `agov` adapter. One
[adapter](src/adapter.rs) verifies document identity and delegates port
extraction to [ODPS](src/adapter/odps.rs) and field extraction to
[ODCS](src/adapter/odcs.rs). The [extension](src/extension.rs) interprets
these facts alongside Governance Core's workspace assessment.

The [example host](examples/orchard/modeling.rs) maps each assessed artifact
to a format 2 element and each declared output link to a relationship.
It preserves the link even when the target is missing.
[Modeling Core 0.0.2](https://docs.rs/anarchitects-modeling-core/0.0.2/)
checks this graph with `validate_model_structure`. This development dependency
stays outside the library's runtime. The example profile `example.orchard`
version 1 describes only this projection.

## Run with the published Method Packs

The [Orchard host](examples/orchard/packs.rs) consumes the public Rust crates
`anarchitects-modeling-core` 0.0.2 and `anarchitects-modeling-metamodel` 0.1.1.
Both and the ZIP reader are development dependencies. Neither Core depends on
the other. Use Rust 1.100.1 in this checkout. No Modeling checkout, npm
package or Node runtime is needed for Cargo execution.

Prepare once with network access. The following commands use an empty
directory and leave both release archives intact.

```sh
cargo fetch --locked
packs=$(mktemp -d)
for method in odcs odps; do
  file="method-pack-$method-0.0.1.zip"
  curl -fsSL "https://github.com/anarchitects/anarchitecture-modeling/releases/download/method-pack-$method%400.0.1/$file" -o "$packs/$file"
done
```

Keep the directory for subsequent runs. These checks run offline.

```sh
cargo run --frozen --quiet -p anarchitects-governance-bitol --example orchard -- --packs "$packs"
cargo run --frozen --quiet -p anarchitects-governance-bitol --example orchard -- --packs "$packs" --json
ORCHARD_PACKS="$packs" cargo test --frozen -p anarchitects-governance-bitol --all-targets -- --include-ignored
```

The regular Nx suite needs no downloads once Cargo is prepared. It skips
the explicit ZIP test. A missing or changed ZIP stops the published run.

| Reviewed release                                                                                            | Semantic pin            | ZIP SHA-256                                                        |
| ----------------------------------------------------------------------------------------------------------- | ----------------------- | ------------------------------------------------------------------ |
| [ODCS 0.0.1](https://github.com/anarchitects/anarchitecture-modeling/releases/tag/method-pack-odcs%400.0.1) | `foundation-odcs@1.0.0` | `22aaa84a1ecd6fc8b4ba8d496ad9a334cef07483dab0d988c0f1193f9961666b` |
| [ODPS 0.0.1](https://github.com/anarchitects/anarchitecture-modeling/releases/tag/method-pack-odps%400.0.1) | `foundation-odps@1.0.0` | `6398525902bab42db1c0e47b9e0a3a907f6e1b194c4fbd2841d967a4c10c59f3` |

The host verifies the archive digest before reading any entry. It calls
`load_method_packs` separately for each method profile with manifest format 1,
M3 contract 1 and the exact coordinates above. Only the host registers
`odps:owned-members@1.0.0` with `foundation:member-group@1`.
The public checkpoint codec assesses each format 2 snapshot. The host checks
the profile and admits only valid models with complete semantic coverage.
The `controls` section shows invalid values and partial coverage when the
registration is withheld.

### Trace the evidence

1. Inspect `odcs.pack`, `odps.pack` and their sibling `assessment` objects.
   The ZIP and example digests identify the originals. Model revisions,
   structural integrity, method results and diagnostic paths describe the models.
2. The [one-way projection](examples/orchard/interchange.rs) exports the
   reviewed snapshot shapes to `interchange` JSON. ODCS covers one table,
   typed fields, quality declarations, latency, team and owner. ODPS covers
   two products, their teams and owners, input and output ports and local
   contracts. IDs connect references. The `odps.links` records retain source
   product and member IDs unavailable in the interchange fields.
3. `artifacts.results` binds each Governance subject to the digest of its
   compact projected bytes and its declared-team result. The fixed assessment
   instant is synthetic. The artifact extension reports validation available
   to the interchange reader alone. Method results live on the source models.
4. In `dependencies.results`, Dispatch input `orders-in` uses Sales output
   `orders-out`. Both and the `batches-out` input dependency resolve to
   `orders-vendor-feed@1.0.0` from the independent ODCS v3.2.0 example.
   `dispatch-batches@2.1.0` exists only as a local ODPS declaration.
   Its external contract remains unverified.
5. Each revision has a fresh assessment and a Modeling
   `compare_document_snapshots` result for contract 1, scope `semantic-model`.
   Governance assesses compatibility only after complete comparison. Tightening
   latency from two hours to one retains the required `order_lines.line_id`
   integer. Changing that field to string breaks this consumer. Renaming the
   Sales port changes the model but preserves the stable input source under
   `retain-input-source@1.0.0`. These synthetic revisions do not upgrade a pack.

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
definitions. The example does no general interchange import, lossless round
trip, external discovery, identity authentication, operational measurement or
business data enforcement. It does not evaluate arbitrary nested fields,
legacy team arrays, management ports, SBOM, views or custom extensions.
Official JSON Schema validation is a separate check. See the upstream
[ODCS](https://github.com/anarchitects/anarchitecture-modeling/blob/method-pack-odcs%400.0.1/docs/proofs/odcs-pack-readiness.md)
and [ODPS](https://github.com/anarchitects/anarchitecture-modeling/blob/method-pack-odps%400.0.1/docs/proofs/odps-pack-readiness.md)
schema checks. A successful schema check cannot prove semantics or resolution.

Harvest keeps [synthetic pins](tests/common/mod.rs). Its `number` field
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
