# Architecture intent and realization

This unpublished Rust integration consumes the [Governance Core v1 contracts](../../../docs/architecture-contracts.md)
in this workspace. The host chooses the source, checks its provenance and
supplies trusted approvals, inventories, rules and expectations. The integration
does no I/O. It leaves source artifacts and both Foundation Cores unchanged.

## Run the synthetic example

Use the [workspace prerequisites](../../../README.md#verify-the-workspace) and
fetch the locked dependencies first. Run from the repository root.

```sh
NX_NO_CLOUD=true yarn nx run governance-architecture-rust:test
cargo test --frozen -p anarchitects-governance-architecture --no-default-features
```

The Nx test target enables the optional `modeling` feature, formatting and
Clippy checks. The Cargo command exercises the independent path without linking
either Modeling crate. The [integration tests](tests/projection.rs) project
the [structured decision](tests/fixtures/decision.json), replace the intent
inventory in the [generation environment](../core/rust/tests/fixtures/generation.json)
and expand the [reviewed binding](tests/fixtures/mappings.json). The engine
satisfies all five expectations. Changing the binding to an inference leaves
all five unverified. The [synthetic Method Pack](tests/projection/modeling.rs)
and a typed snapshot exercise the same workflow with Modeling enabled.

## Project a reviewed source

Pass a separate `Review` with the selected workspace ID, source kind
(`adr` or `modeling`), source ID, exact revision, state, approval ID and
authority. Only `approved` and explicitly `intended` input with a nonblank
approval ID is admitted. Draft, obsolete, unapproved, mismatched and stale
sources yield distinct diagnostics. A host must authenticate decisions and
pin the actual snapshot. A source cannot approve itself.

- `project_decision` reads structured ADR version 1. Stable IDs identify
  capabilities, components, services and interfaces. A component or service
  may realize a capability or expose an interface. Both endpoints must be local.
  No prose, aliases or labels participate in identity resolution.
- `modeling::project` accepts a format-2 `DocumentSnapshot`, a trusted
  `MethodMap`, a pack registry and registered rules. It uses
  [Modeling Core 0.0.2](https://docs.rs/anarchitects-modeling-core/0.0.2/)
  for typed identities and view validation and
  [Metamodel 0.0.3](https://docs.rs/anarchitects-modeling-metamodel/0.0.3/)
  for semantic validation. The versioned map binds exact producer element and
  relationship types to Governance kinds for one complete Method Pack. Supply
  its ID, version and contract version and a dotted numeric mapping version.
  Mapping and pack pins must agree. Identity, profile, revision, original type,
  mapping and validation provenance remain available on the inventory.

Both functions return the same composed inventory shape. Its workspace declares
`architecture-intent` version 1 and preserves per-record references back to the
source. Views retain occurrence-to-entity references in workspace metadata.
Presentation and notation are outside coverage and produce
`presentation-not-projected`. Repeated occurrences never create extra nodes.
Missing or ambiguous packs, incomplete validation, foreign endpoints, ambiguous
identities, unsupported types, nested elements, members, properties, constraint
bindings and unvalidated enrichments yield an error and no usable inventory.
A projection covers only the selected semantics. It confers no implementation
evidence or normative approval on a descriptive relationship.

## Map observed artifacts

Call `mapping::evaluate(environment, rules, expectations)` with a v1 environment,
a v1 mapping document and the existing Core expectation records. Pass an empty
expectation slice for selection alone. Source adapters supply canonical facts.
The tests reuse the [Nx and dbt observations](../core/rust/tests/fixtures/core-migration.json)
and add an independently scoped API operation. Nx discovery stays in Plugins.

Give each intended realization its own mapping ID. Declare the qualified
`from`, `targetWorkspaceId`, both revision pins and competing candidates.
Each candidate records its ID, producer, revision, authority, algorithm
version, confidence and optional integer version range. Four selectors are supported.

| Selector     | Required input                                                                                                                             |
| ------------ | ------------------------------------------------------------------------------------------------------------------------------------------ |
| `explicit`   | Qualified `to` and trusted `reviewId`. Optional `previousName` reports a renamed node without changing its link ID.                        |
| `metadata`   | A host-validated `validationId`. The target node's `metadata.realization` must match this ID, the qualified `from` and both revision pins. |
| `convention` | A `configurationId` and exact nonblank `key` matching the target node's `metadata.architectureKey` in the selected workspace.              |
| `inferred`   | Qualified proposed `to`. Supply a separate explicit decision after review.                                                                 |

Link IDs encode the mapping, candidate and qualified endpoints. A producer's
validation and configuration references must come from trusted host settings.
Core decides precedence, ambiguity and coverage. Inspect errors first, then
composition diagnostics, mapping diagnostics and individual outcomes. A stale
metadata binding fails before selection so a weaker alternative cannot take
its place. Matching display names have no effect.

Cross-inventory realization uses Core's intent-to-artifact `implemented-by`
direction. Local `realizes` and `exposes` retain their source meanings.
Consumption and verification require separate producer semantics.

To obtain a [reconciliation snapshot](../../../docs/architecture-contracts.md#reconciliation-snapshot),
call `mapping::reconcile(environment, rules, expectations)` with the same
inputs. It expands the rules once and delegates to Governance Core. Both the
ADR and Modeling examples produce five verified observations. A failed or
missing observation leaves a diagnostic for the caller. The integration
performs no discovery, model write-back or remediation.
