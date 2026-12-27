# Architecture contracts in Rust Core

The [generation fixture](../packages/governance/core/rust/tests/fixtures/generation.json)
contains two independent inputs to [the Rust example](../packages/governance/core/rust/README.md#checking-architecture-expectations-unreleased-preview).
Pass `{"environment": …}` and `plan` separately to `architecture::assess`.
Both use version 1. An empty `expectations` array runs mapping selection alone.
The host supplies the snapshots, approvals, validation results and observations.
Core checks their consistency. It cannot authenticate the producer or discover
facts outside the supplied inventories.

## Selecting a realization

Keep [composed subject identities and provenance](adr/0001-composed-assessment-subjects.md).
Each plan mapping declares a unique `id`, a qualified `from`, a
`targetWorkspaceId` and the `candidateIds` of competing environment links.
References use `workspaceId` and exactly one of `nodeId` or `relationId`.
Give each intended pair a separate mapping ID. Sources and targets can
participate in several mappings, including many-to-many realizations.
A display name change has no effect. A changed ID needs a new explicit reference.

Each candidate uses `kind: implemented-by` and carries its own source ID,
revision, authority, endpoints and `qualification`. Pin `sourceRevision` and
`targetRevision` to the inventory revisions. Include `algorithmVersion`,
numeric `confidence` in [0, 1], `method` and `reviewState`. An optional
`versionRange` of `{"min":2,"before":4}` accepts target `metadata.version`
2 or 3. Version bounds and artifact versions are unsigned integers.
Revision strings remain opaque. Producers must supply the actual version
or omit the range when they have no such constraint.

Core uses the first eligible rank in this table.

| Method       | Review state | Link authority              | Required decision reference |
| ------------ | ------------ | --------------------------- | --------------------------- |
| `explicit`   | `approved`   | authoritative or intended   | `reviewId`                  |
| `metadata`   | `validated`  | authoritative or discovered | `validationId`              |
| `convention` | `configured` | authoritative or intended   | `configurationId`           |

An inferred method or authority stays a proposal regardless of confidence.
A reviewer can supply a new explicit link alongside it. Proposals and
rejected candidates are ineligible. A missing, unsupported, stale, unapproved
or mis-scoped candidate prevents fallback in that mapping. A repeated ID
also prevents selection. Equal-rank winners for the same target are duplicates.
Different targets conflict for explicit decisions and are ambiguous otherwise.
Neither ID order nor confidence breaks ties.

Inspect `mappings[].status`, `selected`, `candidates` and `diagnostics`.
Only a verified mapping has a selected link. The report retains the original
links, including algorithm and decision provenance. Candidate IDs, mapping IDs
and expectation IDs order their respective collections by UTF-8 bytes.
Opaque producer data keeps its internal ordering.

## Checking one expectation

Each plan expectation pins an `id`, a nonblank `version`, a qualified intent
`subject`, `mappingId`, `targetWorkspaceId`, `environmentId`, `diagnosticRef`
and a source with `sourceId`, `revision` and `reference` (for example an ADR).
Select one version per ID in a plan. The intent inventory must match the source
and revision. Only `authority: authoritative` with `approvalState: approved`
can make a normative assertion. Descriptive links alone produce no expectations.
A different environment yields `not-applicable`. Other scope mismatches,
unapproved expectations and unresolved mappings yield `unverified`.

The `evidence` object selects one composed requirement by `requirementId`
and pins its qualified `reference`, `evidenceId`, `capabilityId`, exact
capability `version` and the observation inventory's `sourceId` and `revision`.
Implementation and observation inventories must be discovered or authoritative.
The same applies to explicit authority on their selected records or evidence.
A declared capability can omit `status` or declare `available`. Unsupported,
inaccessible, stale or unknown availability leaves the check unverified even
when a cached report exists.

The selected evidence item needs metadata with `status: complete`, the current
`environmentId`, the selected implementation reference as `subject` and
its exact inventory `revision`. This binds independent evidence to the right
artifact and snapshot. Missing declarations, incomplete observations and
unknown conclusions leave the outcome unverified.

| Predicate kind         | Observation and decision                                                                                                                                                         |
| ---------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `required-realization` | An `implementation-scan` must explicitly report boolean `metadata.present`. True satisfies the expectation and false violates it.                                                |
| `forbidden-dependency` | A direct `dependency` from the implementation node to the qualified local `target` violates the restriction. Configured extensions and dependencies on other nodes are distinct. |
| `required-interface`   | A local `exposes` edge to the qualified interface `target` satisfies the expectation. Its confirmed absence violates it.                                                         |
| `required-evidence`    | The observation type must match `evidenceType`. An explicit `metadata.conclusion` of `success`, `failure` or `partial` yields `satisfied`, `violated` or `partial` respectively. |

Both edge checks require a present implementation, a resolved target and an
`implementation-scan` listing the relevant kind in `metadata.completeRelations`.
This declaration covers the outgoing edges of this subject at this revision.
An incomplete scan cannot demonstrate that a forbidden dependency is absent.

An optional inline `waiver` applies only to its enclosing version and scope.
It needs an ID (`id`), `authority: authoritative` and an RFC 3339 `expiresAt`
strictly later than the environment's `asOf`. It changes a violation or partial
result to `waived` while retaining `baseStatus`. It cannot waive missing evidence.

## Reading the result and reusing the proof

Invalid compositions retain their existing diagnostics and withhold all
outcomes. Malformed plans, unknown predicates, duplicate mapping or expectation
IDs and unsupported plan versions return an evaluation error. For a valid
plan each entry in `outcomes` contains the exact expectation, selected link ID
and implementation reference when available, status, base status, diagnostic
and coverage gaps. `findings` retains those same records for violations,
partial, unverified and waived results. Only `satisfied` establishes compliance
for an individual check. There is no aggregate verdict.

Run `NX_NO_CLOUD=true yarn nx run governance-core-rust:cargo-test`.
The [tests](../packages/governance/core/rust/tests/architecture.rs) change
a configured Method Realization Pack into a direct dependency, remove an
interface, invalidate observations and review an inferred proposal. They also
reuse the [migration proof](../packages/governance/core/rust/tests/fixtures/core-migration.json)
to show why coverage of a failed test cannot establish success.

The [optional Rust integration](../packages/governance/architecture/README.md)
projects a reviewed Modeling snapshot or structured ADR into an intent inventory.
Hosts supply normative expectations separately. The integration expands
reviewed mappings, validated metadata, conventions and proposals into qualified
candidates. Inventory producers retain responsibility for discovery.
[Reconciliation](https://github.com/anarchitects/anarchitecture-governance/issues/39)
can consume the selections and versioned outcomes. The public Rust
`architecture::Predicate` and `architecture::Outcome` types provide the
bounded vocabulary for future rules and assessments. Core needs no external
model runtime, product-specific logic or profile language.
