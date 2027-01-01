# Orchard cross-foundation example

The [Governance Bitol library](../packages/governance/bitol/README.md)
checks supplied JSON documents. Orchard is a separate example host that
also exercises Modeling's public APIs.

## Run the example

Choose the [published Method Packs](#run-with-the-published-method-packs)
to trace a Dispatch input to the Sales output and an independent contract.
The original harvest scenarios below run without external files.

Run [Orchard](../packages/governance/bitol/examples/orchard/main.rs) from the workspace root with the
[workspace prerequisites](../README.md#verify-the-workspace) and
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

| Catalog revision                                                                | Model structure           | Output contract check                         | Consumer of `harvest.kilograms` |
| ------------------------------------------------------------------------------- | ------------------------- | --------------------------------------------- | ------------------------------- |
| `snapshot-5`                                                                    | Valid                     | Resolves at 2.0.1                             | Baseline requires `number`      |
| `no-contract`                                                                   | `model.missing-reference` | `dangling-contract`                           | No contract to compare          |
| [`added-field`](../packages/governance/bitol/tests/fixtures/added-field.json)   | Valid                     | `version-mismatch` at 2.1.0 against pin 2.0.1 | Compatible, still `number`      |
| [`changed-type`](../packages/governance/bitol/tests/fixtures/changed-type.json) | Valid                     | Resolves at the new pin 3.0.0                 | Incompatible, now `string`      |

The failures are intentional. A successful run means the assessments ran.
In the JSON, inspect `structure.diagnostics`, `references.results` and
`compatibility.results` for the diagnostic, expected and actual versions,
and the before and after declarations. Follow each `nodeId` to
`artifacts.results` for the document digest and pack pins.

The [baseline](../packages/governance/bitol/tests/projection.rs) uses two original synthetic documents.
Both have source evidence, so the
[composed report](adr/0001-composed-assessment-subjects.md)
says `covered`. Only the contract declares a team.

| Document                                                                     | Standard and artifact version | Declared team policy              |
| ---------------------------------------------------------------------------- | ----------------------------- | --------------------------------- |
| [Harvest weights](../packages/governance/bitol/tests/fixtures/contract.json) | ODCS v3.2.0, artifact 2.0.1   | Passed for `odcs:orchard-harvest` |
| [Daily yield](../packages/governance/bitol/tests/fixtures/product.json)      | ODPS v1.1.0, artifact 1.4.0   | Failed for `odps:orchard-yield`   |

### What runs where

The example calls the public Rust APIs in this checkout. It needs no
Blueprint project, sibling checkout or installed `agov` adapter. One
[adapter](../packages/governance/bitol/src/adapter.rs) verifies document identity and delegates port
extraction to [ODPS](../packages/governance/bitol/src/adapter/odps.rs) and field extraction to
[ODCS](../packages/governance/bitol/src/adapter/odcs.rs). The [extension](../packages/governance/bitol/src/extension.rs) interprets
these facts alongside Governance Core's workspace assessment.

The [example host](../packages/governance/bitol/examples/orchard/modeling.rs) maps each assessed artifact
to a format 2 element and each declared output link to a relationship.
It preserves the link even when the target is missing.
[Modeling Core 0.0.2](https://docs.rs/anarchitects-modeling-core/0.0.2/)
checks this graph with `validate_model_structure`. This development dependency
stays outside the library's runtime. The example profile `example.orchard`
version 1 describes only this projection.

## Run with the published Method Packs

The [Orchard host](../packages/governance/bitol/examples/orchard/packs.rs) consumes the public Rust crates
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
2. The [one-way projection](../packages/governance/bitol/examples/orchard/interchange.rs) exports the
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
