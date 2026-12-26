# ADR 0001 — Compose assessment subjects above the workspace

**Accepted** by Johan on 26 December 2026 for [Governance #43](https://github.com/anarchitects/anarchitecture-governance/issues/43).

## Context

An intent inventory and an implementation inventory can both name a node
`orders`. A third source can supply evidence about a dependency. Flattening
these inventories would let local IDs collide, let one producer satisfy
another's evidence requirements and change the population used for health.
Changing every local ID would also break existing policy and adapter callers.

## Decision

Keep `GovernanceWorkspace` as one inventory. A host selects a subject by
supplying either its existing single-workspace request or one `environment`
to Rust Core's `composition::assess_subject`. The former delegates to
`assessment_artifacts` unchanged, including adapter normalization, exception
handling, diagnostics and the artifact shape. The latter uses the following
version 1 contract. Mixing the two inputs is an error.

### Identity and provenance

- An environment has an ID, an explicit RFC 3339 assessment instant with an
  offset, one or more inventories, links and evidence requirements. Each
  inventory wraps a canonical workspace with its producer's `sourceId`,
  `revision` and `authority`. Several workspaces can come from the same
  source. Give each a distinct workspace ID, including snapshots of different
  revisions selected together.
- Identify a node by `{workspaceId, nodeId}` and a local relation by
  `{workspaceId, relationId}`. IDs are nonblank, case-sensitive strings.
  Node, relation and capability IDs each have their own workspace-local
  namespace. Local relation endpoints resolve only to local nodes. Require
  stable producer IDs before composition. The single-workspace normalizer
  can replace duplicates or synthesize positional IDs, so a host must check
  raw source collisions before that information is lost.
- Only environment `links` connect inventories. A link owns its ID, kind,
  qualified `from` and `to`, source ID, revision, authority and optional
  evidence. It leaves local graphs intact. Matching names, paths, local IDs
  or source labels never create links. An inferred link remains an inference.
- Return the selected environment with inventories ordered by workspace ID
  and nodes, relations, capabilities, links and requirements ordered by their
  respective IDs in UTF-8 byte order. Preserve producer metadata, diagnostics,
  record-level authority, evidence, extensions and their internal ordering.
  The input instant anchors generated local signals and policy evaluation.
  It cannot establish when evidence was collected.

### Assessment and coverage

A host opts each inventory into built-in policy evaluation with a local
`profile`. Existing applicability rules run on that workspace alone. Each
result in `assessments` carries its workspace ID, which qualifies all local
findings, metrics and scores. Other inventories supply context and evidence.
A composition has no overall health score. Mixing different profiles,
populations and evidence quality would make the number misleading.

The environment aggregates capability declarations by workspace and
capability ID. An explicit requirement selects a node or relation and asks
for a capability in that workspace and one evidence ID on that record.
A supplied version requires an exact match. Links and other inventories
cannot supply missing evidence implicitly. Report all applicable gaps for
each requirement, including a missing capability, version mismatch, absent
or duplicate evidence, or matching evidence without a nonblank type.

| Environment status | Meaning                                                                                  |
| ------------------ | ---------------------------------------------------------------------------------------- |
| `invalid`          | Identity or reference diagnostics prevent assessment.                                    |
| `not-assessed`     | No evidence requirements were selected. Local policy results may still exist.            |
| `unverified`       | At least one requirement has a gap, regardless of local health.                          |
| `covered`          | Every selected requirement has its declared capability and one matching evidence record. |

Check identities and local endpoints before resolving links and requirements.
Reject duplicate or missing IDs within a namespace. A reference with both
selectors is ambiguous. An unqualified ID shared by several workspaces is
ambiguous even if one seems likely. A unique unqualified ID still lacks a
workspace. Report missing selectors and unknown workspaces, nodes and relations
explicitly. Return sorted diagnostics with the offending location or identity
and withhold partial results. Malformed envelopes, unsupported versions,
missing provenance and invalid profiles return an evaluation error.

### Worked example and consequences

In the [synthetic fixture](../../packages/governance/core/rust/tests/fixtures/composed-assessment.json),
a reviewer proposes a correspondence between two `orders` nodes. A separate
observation connects the implementation's `writes` relation to an evidence
node. Both declare a `trace` capability at different versions. Removing the
sample leaves its requirement unverified even though the implementation still
has a trace. Only the implementation receives a health score.

See the [Rust usage example](../../packages/governance/core/rust/README.md#choosing-an-assessment-subject-in-the-development-checkout).
The host owns source loading, profile selection and reporting under
[Community #300](https://github.com/anarchitects/anarchitecture-community/issues/300).
Coverage alone cannot establish freshness, approval, realization or
conformance. Those decisions remain with the expectation, mapping and
reconciliation work. Existing package identities, bridges and fallback
behavior remain unchanged.
