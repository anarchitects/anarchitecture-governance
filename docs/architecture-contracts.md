# Architecture contracts in Rust Core

The [generation fixture](../packages/governance/core/rust/tests/fixtures/generation.json)
contains two independent inputs to [the Rust example](../packages/governance/core/rust/README.md#checking-architecture-expectations).
Pass `{"environment": …}` and `plan` separately to `architecture::assess`
for individual checks or `architecture::reconcile` for an explained snapshot.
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

Two optional time constraints use the environment's explicit `asOf` instant.

- Set `effectiveFrom` on an expectation to an RFC 3339 instant. An approved
  expectation starts applying at that instant. Before then, reconciliation
  reports a planned transition separately from an environment mismatch.
- Set `evidence.maxAgeSeconds` to a nonnegative integer to require RFC 3339
  `metadata.observedAt` on the selected evidence item. The exact age limit
  is inclusive. Missing, invalid, future or expired observations cannot
  establish compliance. Without an age limit, exact revision pins and the
  producer's completion and availability declarations still apply.

## Reconciliation snapshot

`architecture::reconcile` uses the same composition, link selection and
predicate evaluation as `assess`. It requires intended or authoritative
intent records. An inferred endpoint or an inferred edge alone cannot prove
a dependency or an interface. The report retains the original expectation
and uses the tuple of environment ID, expectation ID and expectation version,
encoded as a JSON string, as its stable outcome and finding ID.

Read `status` and `baseStatus` alongside `category`. A waiver preserves
the gap and the underlying verdict. A `hint` suggests a review action. It
does not authorize a change. The report includes the following evidence.

- `sources` identifies each workspace, producer, revision and authority.
  `ruleVersion` pins the reconciliation rules independently of the schema.
  Follow `linkId` to the selection in `mappings` for mapping provenance.
- `relations` lists the observed, qualified edges behind the predicate.
  `observation` includes the selected report's ID, type, scope and relevant
  facts. The expectation pins its evidence workspace, record, capability,
  version and revision. Unresolved links retain their mapping diagnostics.
- `coverage` counts expectations by outcome and by stage. Each check records
  `intent`, `mapping`, `capability` and `verification` as `verified`,
  `unverified` or `not-checked`. A verified observation can prove a violation
  or a partial result. A failed stage leaves later stages unchecked.
  Out-of-scope and future expectations skip verification. Counts omit zero
  entries. `requiredRealizations` counts the underlying realization outcomes
  before waivers. A total of zero makes no conformance claim.
- `localSnapshots` preserves the existing metric snapshot for each inventory
  with a local profile. Architecture findings do not alter local health.

In the [reconciliation tests](../packages/governance/core/rust/tests/reconciliation.rs),
the engine's direct dependency points to `implementation/method-pack` and
produces `forbidden-dependency`. A separate reviewed worker mapping with a
complete negative scan produces `missing-realization`. A missing mapping
instead yields `traceability-gap`. Missing evidence, unsupported capabilities,
retrieval errors, stale reports and inconclusive observations remain unverified.
Only declared expectations are checked. Unmapped inventory records do not
automatically constitute unexpected implementation or drift.

## Architecture baseline drift

The [Core 0.0.3 example](../packages/governance/core/rust/README.md#checking-architecture-expectations)
compares two observations of the same generation environment. Use
`architecture::baseline_snapshot(input, plan, context)` for each instant and
`architecture::compare_baselines(&before, &after)` in chronological order.
The host supplies trusted approvals, exact versions and a fixed `asOf`.
Core does no file access, clock lookup or version resolution for this workflow.

Pass the same environment request and Core plan as for reconciliation. In
`context`, reuse the CLI plan's `baseline` separately from the Core plan.
List extension IDs and versions in `extensions`, using an empty object when
none participated.

```json
{
  "baseline": {
    "id": "engine-policy",
    "revision": "policy-3",
    "approvalId": "review-7",
    "environmentId": "generation",
    "ruleVersion": "1"
  },
  "extensions": { "observer": "1.0" }
}
```

The serializable v1 `ArchitectureSnapshot` holds the context, assessment
instant and reconciliation report. Only this snapshot adds the ordered
environment to the report. It retains workspace profiles, source revisions,
links, capabilities, requirements, qualified records and local metric snapshots.
Protect stored snapshots like the source artifacts. Only compare trusted
snapshots. The envelope checks cannot authenticate an approval or verify
the contents of a file against its producer.

If a host cannot retrieve a required source, include a nonempty `failures`
map in the context, for example `{"observer":"permission-denied"}`. Supply
the environment header with version, ID and instant. Core skips evaluation,
records no report and returns an incomplete comparison without inferring
removals from a partial inventory. For a retrieved workspace that reports
an inaccessible capability or stale observation, keep the actual records.
Core can still compare other observations. Invalid compositions, mismatched
pins, different environments and reversed instants return errors.

### Interpret a comparison

Read `status` first. `incomplete` takes precedence when either assessment
failed, contains partial or unverified checks, has no expectations or lacks
comparable local metric values. Inspect both summaries for failures, coverage
and gaps. Otherwise `changed` indicates a recorded difference and `unchanged`
means no differences in the compared facts. A persistent violation can be
unchanged. Advancing the clock alone produces no drift unless it affects
evaluation, such as a freshness window, planned transition or waiver expiry.

- `changes` pairs records by stable, qualified identity. `domain` distinguishes
  intent, implementation, mapping, evidence, scope, policy and evaluation.
  `before` and `after` preserve the values and provenance. Source revision
  changes appear separately from edits to individual nodes or relations.
  Additions and removals describe observations within the supplied scope.
  Missing observations behind inaccessible capabilities have change `unknown`.
- Follow an expectation by ID across versions. Each outcome carries its
  versioned finding ID, exact expectation, mapping and verification trace.
  `lost-verification` marks a satisfied check that became partial or unverified.
  `planned` retains the approved `effectiveFrom` date. `effective` marks
  activation of that dated check. `unexpected-dependency` requires a
  previously satisfied boundary on the same implementation and predicate.
  Tightening the policy alone cannot establish that an edge was added.
- For a node or relation, `impact` lists related expectations with their
  intent subjects and direct observed consumers of the node or edge source.
  Configured extensions do not establish hard dependencies. These references
  support investigation without claiming causality or transitive impact.
- `localComparisons` reuses metric snapshot comparison within a workspace
  with the same producer and profile. A missing numeric series yields a null
  comparison. Profile changes appear as policy changes. There is no combined
  environment score.

The [time-paired tests](../packages/governance/core/rust/tests/architecture_drift.rs)
exercise these distinctions. [#68](https://github.com/anarchitects/anarchitecture-governance/issues/68)
owns snapshot files and CLI commands. Root-cause hypotheses and proposed
interventions remain separate from observed differences.

## Remediation proposals

Use `architecture::propose_remediation(&report, &context)` with a trusted,
unfiltered v1 `architecture::reconcile` result. The smallest context is
`{"version":1}`. The [Rust example](../packages/governance/core/rust/README.md#checking-architecture-expectations)
shows the full call. No earlier snapshot is required.

The advisory result keeps the original findings, coverage, mappings and
source revisions. Follow each proposal's `findingIds` to the observations,
diagnostics and exact expectation versions. Mapping confidence describes
the selected link. The causal hypothesis has no numeric confidence score.

- Multiple verified boundary violations that point to one identical
  dependency share an upstream proposal. The key includes environment,
  workspace, producer, revision and relation ID. The hypothesis names
  the edge and its source implementation. Multiple possible edges require
  triage. Shared names, similar messages or matching targets cannot join findings.
- A superseding decision or intent mismatch calls for architecture review.
  Mapping gaps call for mapping review. Partial, stale or unavailable
  observations call for evidence collection. These cases leave the cause
  unknown. Confirmed missing realizations and interfaces prompt implementation
  review. A failed check alone requires triage.
- Waived findings remain visible. Waived, satisfied and out-of-scope
  expectations generate no work. No proposal changes a verdict, authorizes
  an exception, edits a source or creates a task.

### Supply review context

Use the exact `finding.id` strings from the report. The following example
assumes a boundary finding and a failing contract check in the same run.
Both `annotations` and `constraints` are optional.

```json
{
  "version": 1,
  "annotations": {
    "[\"generation\",\"method-boundary\",\"1.2\"]": {
      "reference": "inventory-review-7",
      "owner": "engine-team",
      "impact": ["pack-loading"],
      "weight": 3
    }
  },
  "constraints": [
    {
      "before": "[\"generation\",\"method-boundary\",\"1.2\"]",
      "after": "[\"generation\",\"test\",\"1.2\"]",
      "reason": "Verify isolation before investigating the downstream contract failure."
    }
  ]
}
```

Each annotation requires a source `reference`. To flag obsolete intent,
supply an `architectureReview` string explaining the review and cite the
decision in `reference`. This routes that finding to a separate architecture
review while preserving the original observation. The host checks attribution
and relevance to the current run. Unknown or waived finding IDs are rejected.

For a shared proposal, Core preserves the union of supplied impact references
and uses the highest supplied unsigned 32-bit weight. An absent weight stays
null. Conflicting owners stay in the annotations, with a null proposal owner
and a `conflicting-owners` diagnostic in `unknowns`. Core supplies no effort
estimate or default priority.

### Interpret the order

Read `steps` for the proposed sequence. The `proposals` array is an ID-sorted
lookup. Each review batch has a verification step covering every underlying
finding. Collect fresh evidence and rerun the applicable expectations before
proceeding to dependent proposals.

1. A `before` constraint makes the first proposal a prerequisite of the
   second. The output retains its reason and lists dependencies in `requires`.
2. Among ready proposals, the highest supplied weight goes first. Unweighted
   proposals join that batch. Ties and missing comparisons produce
   `ambiguous-order`. Within a batch, ID order serves only to stabilize output.
3. Cycles, including a constraint internal to a merged proposal, yield
   `cycle`. A downstream dependent receives `blocked-by-cycle`. The proposals
   remain inspectable and are excluded from the steps. Independent work can
   still proceed.

The [remediation tests](../packages/governance/core/rust/tests/remediation.rs)
exercise three decisions affected by one dependency, obsolete intent and
inconclusive evidence. The CLI tests cover [#82](https://github.com/anarchitects/anarchitecture-governance/issues/82) through the same command boundary.

### Plan interventions with agov

Starting with agov 0.0.4, `plan` groups related findings. Run the
[CLI example](../packages/governance/cli/README.md#reconcile-architecture-intent)
with the direct dependency variant. Keep the environment and approved
plan separate. The CLI reconciles them afresh and sends the complete result
to Core. The JSON report retains `recommendations` for existing consumers.
Use `remediation.proposals`, `steps` and `diagnostics` for grouped planning.
Join `findingIds` to the original `findings` for the decision, qualified
model element, mapping, evidence and observed relations.

The following POSIX shell example uses `jq` and the synthetic fixture.
Run it in the directory containing the five inputs with `agov` 0.0.4
on PATH. The review reference and location are example
reviewer inputs. In a real assessment, supply only independently reviewed
facts. Omit the context entirely to start with discovery requests.

```sh
set -- --environment environment.json --plan plan.json --fail-on none
agov reconcile "$@" --output report.json
jq '{
  version: 1, baseline, sources,
  annotations: {
    (.findings[] | select(.expectation.id == "method-boundary") | .id): {
      reference: "dependency-review-8",
      owner: "engine-team",
      impact: ["pack-loading"],
      weight: 3,
      action: {
        location: {workspaceId: "implementation", repository: "example/engine", path: "src/load.rs"},
        severity: "high", criticality: "generation", effort: "two days", confidence: 0.8,
        review: "release-deployment"
      }
    }
  }
}' report.json > review.json
agov plan "$@" --remediation-context review.json --output actions.json
agov plan "$@" --remediation-context review.json --format github --output draft.md
```

Expect one upstream proposal targeting the `method-pack` relation at
`build-9`, a release review and a subsequent verification step. The violation
remains visible even though `--fail-on none` permits exit 0. Review the
draft for private details before sharing it. This command never contacts
GitHub, assigns work, approves waivers or applies changes.

- `--remediation-context` accepts the [Core context](#supply-review-context)
  plus the exact report `baseline` and complete `sources` in any order.
  Review the context again when a pin changes. References describe the
  reviewer's evidence. The CLI does not authenticate it or scan repositories.
  Unknown or waived findings, stale pins and invalid fields exit 2. An
  unreadable context exits 3.
- Each annotation can include an optional `action`. A `location` supplies
  a repository identifier, repository-relative path and workspace ID.
  The CLI resolves the source and revision from the current inventory for
  the implementation, architectural subject or evidence producer according
  to the proposal. Mapping review uses the expectation's mapping ID.
  Where a file or owner is unknown, follow the proposal's `discovery`
  requests. Never derive a path from a matching name.
- `severity`, `criticality` and `effort` are optional reviewer descriptions.
  `confidence` (0–1) applies to the proposed action. It changes neither
  link confidence nor the hypothesis. Only explicit `weight` and
  [prerequisites](#interpret-the-order) influence scheduling.
- For a verified violation, `review` can request `release-deployment`
  or `exception-review` within the same action. Neither is a decision.
  Use `architectureReview` for obsolete intent instead. Cycles remain
  unscheduled and ties stay in one batch. Ordering diagnostics do not
  change the reconciliation gate.
- `--format github` writes a Markdown issue draft with whole-plan coverage,
  proposals, dependencies, verification instructions and finding traces.
  Action numbers are local display labels. Use JSON IDs for automation.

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
`mapping::reconcile` expands these inputs and returns the Core snapshot.
The public Rust
`architecture::Predicate` and `architecture::Outcome` types provide the
bounded vocabulary for future rules and assessments. Core needs no external
model runtime, product-specific logic or profile language.

## Native CLI workflow

[agov 0.0.4](../packages/governance/cli/README.md#reconcile-architecture-intent)
reads two JSON files. No live adapter, Workbench, Nx installation or
profile discovery is required. A producer supplies the projected intent,
observations and candidate links before the command runs.

- [environment.json](../packages/governance/cli/tests/fixtures/reconciliation/environment.json)
  uses the same v1 manifest as `assess --environment`. Pin each source revision,
  resolve artifact paths relative to this manifest and supply a fixed `asOf`.
  Inventory profiles contribute local snapshots only.
- [plan.json](../packages/governance/cli/tests/fixtures/reconciliation/plan.json)
  contains a nonempty Core v1 plan plus `baseline`. Its five required strings
  identify the approved policy (`id`, `revision`, `approvalId`), the exact
  `environmentId` and reconciliation `ruleVersion` (currently `"1"`).
  Supply a trusted, reviewed plan. The CLI checks the environment and rule
  pins and records the approval reference. It cannot authenticate that review.
  Revisions and versions are literal identifiers. No version lookup occurs.
  The runtime passes the plan without the baseline to Core. Core checks
  each expectation's approval, intent, mapping, capability and evidence.

### Consume the report

`reconcile` emits the [v1 snapshot](#reconciliation-snapshot) plus
`command`, `baseline`, `gate` and `success`. For a failing check, start
with its stable finding ID, then follow `expectation.diagnosticRef`,
`mappingDiagnostics`, `linkId`, `observation` and `relations`.
`explain --expectation <id>` sets `focus` and selects that expectation's
outcomes, findings and mappings. Coverage and gating still describe the
whole plan. `plan` includes the full snapshot and adds `recommendations`
with `findingId`, `diagnosticRef`, `suggestion` and `executed: false`.
The [remediation plan](#plan-interventions-with-agov) groups those findings
into proposals and orders the review and verification steps.
Use JSON for automation and Markdown for review. There is no SARIF output
because the contract does not guarantee source locations or tool severity.

For completed reports, `success` means `gate.exitCode` is 0. Read
`gate.hasViolation`, `gate.incomplete` and the individual outcomes even
when the selected `gate.failOn` allows a pass. Each applicable expectation
participates. A valid waiver retains its underlying status in the report.

| Exit | Meaning                                                  | When it fails                   |
| ---- | -------------------------------------------------------- | ------------------------------- |
| 0    | Gate passed                                              | No selected failure             |
| 1    | Proven violation                                         | `both` (default) or `violation` |
| 2    | Invalid options, configuration, composition or output    | Always                          |
| 3    | Unreadable input, failed source or inaccessible evidence | Always                          |
| 4    | Unverified or partial outcome, or no applicable checks   | `both` or `unverified`          |

Use `--fail-on none` for advisory policy results. An unavailable producer
takes precedence over a violation, then incomplete verification. Pre-report
errors emit structured JSON on stderr. A completed report remains available
on stdout or in `--output` even when its gate fails.

### Run from CI or Nx

With agov 0.0.4 on PATH, run the following from any workspace
containing the five fixture files under `governance/`.

```sh
agov reconcile --environment governance/environment.json --plan governance/plan.json --output report.json
```

In an Nx consumer, place this target under `targets` and run it after
the evidence producer. For a Yarn workspace, use
`NX_NO_CLOUD=true yarn nx run <project>:architecture` with the project name.
Keep caching off for externally supplied evidence.

```json
{
  "architecture": {
    "executor": "nx:run-commands",
    "cache": false,
    "options": {
      "command": "agov reconcile --environment governance/environment.json --plan governance/plan.json --fail-on both"
    }
  }
}
```
