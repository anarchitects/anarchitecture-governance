# Governance Core cutover

**Community remains the sole development and release source until accepted handoff.**
Johan accepted [parity](core-parity.md) for [#7](https://github.com/anarchitects/anarchitecture-governance/issues/7).
The handoff needs no release or consumer upgrade.
Johan validated the [backlog roadmap](core-backlog.md) for #9.
Transfers and new Core development follow accepted cutover.

## Evidence for the decision

- [Community main](https://github.com/anarchitects/anarchitecture-community/tree/9285dc5d9a8e96aa9554b7a58e82225b6163e37b) still matched the [admitted commit and tree](community-baseline.json). No intervening Core change. [Community #842](https://github.com/anarchitects/anarchitecture-community/issues/842) continues to freeze discretionary Core work only.
- Governance main at the [#15 merge](https://github.com/anarchitects/anarchitecture-governance/commit/adf1907c3a43d800a66a94be549fcd75c809cccf) has tree `19817fda7dcf30ac3c1423a5ddcaca7303d23f31`, identical to the accepted PR head. The [ten installs](core-parity.md#installed-comparison-and-rollback) cover macOS ARM64 native and Linux x64 JavaScript under Docker Desktop emulation. The Plugins Nx probe used test overrides. Plugins keeps its host, adapter and extension. Blueprint adoption remains independent.
- [PWG's decision](https://github.com/anarchitects/anarchitecture-meta/issues/96#issuecomment-7885251832) and the [landed registration](https://github.com/anarchitects/anarchitecture-meta/issues/96#issuecomment-7904810131) establish the intended home. [ADR-0023](https://github.com/anarchitects/anarchitecture-meta/blob/30854c1f69b54e57d68073b51ca44e403e9fceac/adr/0023-independent-modeling-foundation.md#governance-core-placement-amendment) preserves Community authority until acceptance. The [architecture inventory](core-extraction.md#architecture-review-23-december-2026) still matches Meta and Community. This review covers a private local rehearsal only.
- Repeated the [#14 release checks](release-readiness.md#rehearsal) on the merged Governance revision. All 17 original tag mappings and the 0.4.5 changelog matched. Both npm provenance checks and all three archive digests matched. npm served `@anarchitects/governance-core` 0.4.4 on `latest` and 0.4.5 on `next`. crates.io served unyanked `anarchitects-governance-core` 0.0.1. The Nx preview selected no bump on either line.

## Decision boundaries

**[#6 · Cutover readiness](https://github.com/anarchitects/anarchitecture-governance/issues/6) was accepted on 24 December 2026.** The original criteria grouped continuity with production publisher bindings. Johan accepted continuity for the move using parity, the [first comparison point](release-readiness.md#release-history-and-independent-versions) at `1742921`, [public clearance and protections](core-disclosure.md), and [approval and signed packaging evidence](release-readiness.md#verified-rehearsal-at-23). Reuse those results within their scope. No further rehearsal or publisher implementation is due solely for extraction.

**[#8 · Canonical handoff](https://github.com/anarchitects/anarchitecture-governance/issues/8) is the current operation.** Verify the effective baseline, installed consumer routes, retirement of Community Core development and publishing authority, and rollback. Record Johan’s decision and the effective revisions as [described below](#decision-execution-and-rollback). A usable legacy publisher blocks transfer. An inactive destination publisher does not. Keep Community history, releases and tags intact.

**[#25 · Production publication](https://github.com/anarchitects/anarchitecture-governance/issues/25) belongs to the next genuine release.** Keep publication disabled. Before activation, verify production signing, protected transport, exact registry bindings and recovery access. Use [the existing release controls](release-readiness.md#from-rehearsal-to-an-authorized-release), standard Nx Release and applicable Modeling mechanisms. Verify actual distribution, provenance and [Community #839](https://github.com/anarchitects/anarchitecture-community/issues/839) against that release. Handoff grants no release permission.

## Community rehearsal

A disposable copy of `9285dc5` on macOS ARM64 simulated retirement. The draft Git tree was `faf84d5a988791928e6ded83c89619f59e5819b7`. The local patch has SHA-256 `91b5aea3c230d3883f46e6ec08d7945f5b57bd9e9068507e047a1ad2ae14ed45` and stays outside this repository's history. The real Community checkout, publisher settings, registry entries and release history stayed unchanged.

**Source removal alone failed.** Nx sync removed the root and six library references but left six stale `tsconfig.spec.json` references. Four typechecks failed and two could not start. Three CLI tests read the missing local manifest or source. The family validator separately failed on the missing manifest.

The corrected draft provides this checklist for the Community change.

1. Retire the Core workspace, Rust and Node-API projects, Core-only root Cargo files, build tools and reference verifier. Remove their Nx inputs, Vitest and Renovate entries, release selection and root gate tasks. Preserve the [#809 evidence](https://github.com/anarchitects/anarchitecture-community/tree/9285dc5d9a8e96aa9554b7a58e82225b6163e37b/.release/governance-809), request history, licenses and tag protections.
2. **Keep a README at `packages/governance/core/README.md`.** Both immutable npm manifests link to this public directory. Keep the public issue tracker and link the [0.4.4](https://github.com/anarchitects/anarchitecture-community/blob/e73a7b4cbb0dadc1df99de1178656fde2539784a/packages/governance/core/README.md) and [0.4.5](https://github.com/anarchitects/anarchitecture-community/blob/e7c81fe195cdbbb227379e06fc5581461c3083d0/packages/governance/core/README.md) instructions. Update ownership, contribution and package guides. Point historical replay instructions at immutable Community revisions.
3. Remove all 13 TypeScript references and only the Core workspace lock entry. Preserve the six manifests, the npm resolution in `yarn.lock` and the Python runtime pin. Check installed package boundaries and external graph edges in Community. Keep Core implementation checks in Governance.
4. Remove the special preparation lane, Cargo upload and credential wiring. Reject Core release, publication and channel changes in the shared controller, including old records and new versions. Preserve historical readback, unrelated release paths and the other 20 release projects. Check live permissions separately, including outstanding jobs and previously issued records.

Run on the actual Community candidate with its locked dependencies and Python build requirements, independent of Governance.

```sh
export NX_NO_CLOUD=true
yarn install --immutable
yarn nx sync:check
yarn nx run @anarchitecture-community/source:validate-governance-release-gate --skipNxCache
yarn nx run-many -p @anarchitecture-community/source -t validate-release-policy,test-release-policy,test-ci-selection --skipNxCache
```

In the rehearsal, Yarn installed offline with dependency builds skipped. Each of the six consumers resolved the same registry package and all 93 installed files matched the verified 0.4.5 archive. The 24 JS tasks passed with 541 tests. The Python/dbt host passed build, lint, 133 tests and end-to-end checks through its JSON boundary. Python preparation needed PyPI access for `uv-build`. Package checks, 58 release tests and 11 CI selection tests passed locally. Release tests simulated registry operations. No protected workflow ran.

## Decision, execution and rollback

1. Immediately before handoff, check both main revisions, current registry state, outstanding releases and #842 exceptions against the accepted baseline. Revalidate affected evidence on drift. A necessary Core change must land in Community first. In that case [reset the baseline](community-baseline.md#history-and-reset-procedure), import the delta and repeat final parity before proceeding.
2. Record Johan's decision in #8 with the exact Community source and retirement revisions, Governance revision, effective point, verification links, rollback owner and conditions. The proposed scope is generic contracts, evaluation, Rust, bindings and facade only. Johan retains compatibility and release authorization. No disclosure, tag, publication, promotion or adoption follows automatically.
3. Under the agreed handoff, suspend Core writes and publication, drain outstanding work, confirm retirement of the Community route and verify the accepted changes. Check both package identities and all six consumer resolutions again. Only then resume Core work in Governance. Keep publication disabled except for separately authorized operations. Confirm the effective assignment in both repositories and [Meta #96](https://github.com/anarchitects/anarchitecture-meta/issues/96). Link the handoff and [#9](https://github.com/anarchitects/anarchitecture-governance/issues/9) backlog ownership before lifting #842.
4. If a check fails before transfer, keep Community authoritative. If retirement has landed, suspend both routes, preserve receipts and reconcile any writes first. Johan decides on a reviewed revert of the retirement change and any separately authorized binding reversal. Reverify one source and publisher before resuming. Applying and reversing the draft in a disposable Git index restored Community tree `3c74f81fa99f6787c37e21d297f62a87724773c1`. That check covers files only.
5. Consumers can keep the verified lock, use the 0.4.5 JS fallback or restore [compatible published companions](community-baseline.md#consumers-retained-in-community) with exact 0.4.4. The current six source ranges require `^0.4.5`. Keep Rust at exact 0.0.1. Repeat the CLI and dbt assessments after rollback. Never move a tag or retry a confirmed upload.
