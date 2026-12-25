# Governance Core cutover

**Governance Foundation became the sole source for Core development and future releases on 24 December 2026 at 15:45:09 UTC.** Johan’s [handoff decision](https://github.com/anarchitects/anarchitecture-governance/issues/8) took effect when the [required main check](https://github.com/anarchitects/anarchitecture-community/actions/runs/51614361904/job/159545356037) passed on [Community #850](https://github.com/anarchitects/anarchitecture-community/pull/850) after rollback verification. All ten integrated CI jobs passed. Publication stays disabled. No release or consumer upgrade was required.

## Evidence for the decision

- **Source.** The accepted [#7 parity](core-parity.md) covers [Community `9285dc5`](https://github.com/anarchitects/anarchitecture-community/tree/9285dc5d9a8e96aa9554b7a58e82225b6163e37b). The only intervening change, [#849](https://github.com/anarchitects/anarchitecture-community/pull/849), touched two Nest SSR fixture locks. No Core input changed. The [signed retirement merge](https://github.com/anarchitects/anarchitecture-community/commit/db7c91854ea7eebf8ed3983cf8e99e9deff476ab) has the same tree as the successful PR head `9de7563`. The destination is [Governance `8efcb39`](https://github.com/anarchitects/anarchitecture-governance/commit/8efcb393361bbe5a93cd0d0f274f922d970b1084) with [passing CI](https://github.com/anarchitects/anarchitecture-governance/actions/runs/51538135954/job/159280268120).
- **Consumers.** On Community main after #850 the CLI, both TypeScript integrations, both dbt integrations and dbt runtime all resolved the published 0.4.5 package. All 93 installed files matched the verified archive. The unchanged Python host still pins runtime 0.1.9. The [installed comparison](core-parity.md#installed-comparison-and-rollback) covers native and JavaScript behavior, the Python handoff and the Plugins Nx probe. Plugins retains Nx ownership. Blueprint adoption remains independent.
- **History.** All 17 original tag objects and peeled commits matched the [baseline](community-baseline.json). The post-merge registry check verified all three archive digests and both npm provenance statements. npm still served `@anarchitects/governance-core` 0.4.4 on `latest` and 0.4.5 on `next`. crates.io served unyanked `anarchitects-governance-core` 0.0.1.
- **Retirement.** The [old package directory](https://github.com/anarchitects/anarchitecture-community/tree/db7c91854ea7eebf8ed3983cf8e99e9deff476ab/packages/governance/core) retains a support README and its Nx test. No local Core package, build or upload remains. The [Community controller](https://github.com/anarchitects/anarchitecture-community/blob/db7c91854ea7eebf8ed3983cf8e99e9deff476ab/tools/release/execution.mjs#L292-L319) rejects Core release, publication and channel changes, including retained records. No release work was in flight. Johan confirmed that no Community npm trust or Cargo credential can still publish Core.
- **Placement.** [PWG's decision](https://github.com/anarchitects/anarchitecture-meta/issues/96#issuecomment-7885251832), [landed registration](https://github.com/anarchitects/anarchitecture-meta/issues/96#issuecomment-7904810131) and [Community ownership](https://github.com/anarchitects/anarchitecture-community/blob/db7c91854ea7eebf8ed3983cf8e99e9deff476ab/OWNERSHIP.md) establish the scope. Johan retains compatibility, release and rollback decisions.

## Decision boundaries

**[#6 · Cutover readiness](https://github.com/anarchitects/anarchitecture-governance/issues/6) was accepted on 24 December 2026.** The original criteria grouped continuity with production publisher bindings. Johan accepted continuity for the move using parity, the [first comparison point](release-readiness.md#release-history-and-independent-versions) at `1742921`, [public clearance and protections](core-disclosure.md), and [approval and signed packaging evidence](release-readiness.md#verified-rehearsal-at-23). Reuse those results within their scope. No further rehearsal or publisher implementation is due solely for extraction.

**[#8 · Canonical handoff](https://github.com/anarchitects/anarchitecture-governance/issues/8)** covers generic contracts, evaluation, Rust, bindings and the public facade. Make Core changes only in Governance. Community retains the CLI, non-Nx adapters and extensions, dbt host and runtime. See the [rollback procedure](#decision-execution-and-rollback).

**[#25 · Production publication](https://github.com/anarchitects/anarchitecture-governance/issues/25) belongs to the next genuine release.** Keep publication disabled. Before activation, verify production signing, protected transport, exact registry bindings and recovery access. Use [the existing release controls](release-readiness.md#from-rehearsal-to-an-authorized-release), standard Nx Release and applicable Modeling mechanisms. Verify actual distribution, provenance and [Community #839](https://github.com/anarchitects/anarchitecture-community/issues/839) against that release. Handoff grants no release permission.

## Community rehearsal

A disposable copy of `9285dc5` on macOS ARM64 simulated retirement. The draft Git tree was `faf84d5a988791928e6ded83c89619f59e5819b7`. The local patch has SHA-256 `91b5aea3c230d3883f46e6ec08d7945f5b57bd9e9068507e047a1ad2ae14ed45` and stays outside this repository's history. The real Community checkout, publisher settings, registry entries and release history stayed unchanged.

**Source removal alone failed.** Nx sync removed the root and six library references but left six stale `tsconfig.spec.json` references. Four typechecks failed and two could not start. Three CLI tests read the missing local manifest or source. The family validator separately failed on the missing manifest.

The rehearsal established the following retirement checks for #850.

1. Retire the Core workspace, Rust and Node-API projects, Core-only root Cargo files, build tools and reference verifier. Remove their Nx inputs, Vitest and Renovate entries, release selection and root gate tasks. Preserve the [#809 evidence](https://github.com/anarchitects/anarchitecture-community/tree/9285dc5d9a8e96aa9554b7a58e82225b6163e37b/.release/governance-809), request history, licenses and tag protections.
2. **Keep a README at `packages/governance/core/README.md`.** Both immutable npm manifests link to this public directory. Keep the public issue tracker and link the [0.4.4](https://github.com/anarchitects/anarchitecture-community/blob/e73a7b4cbb0dadc1df99de1178656fde2539784a/packages/governance/core/README.md) and [0.4.5](https://github.com/anarchitects/anarchitecture-community/blob/e7c81fe195cdbbb227379e06fc5581461c3083d0/packages/governance/core/README.md) instructions. Update ownership, contribution and package guides. Point historical replay instructions at immutable Community revisions.
3. Remove all 13 TypeScript references and only the Core workspace lock entry. Preserve the six manifests, the npm resolution in `yarn.lock` and the Python runtime pin. Check installed package boundaries and external graph edges in Community. Keep Core implementation checks in Governance.
4. Remove the special preparation lane, Cargo upload and credential wiring. Reject Core release, publication and channel changes in the shared controller, including old records and new versions. Preserve historical readback, unrelated release paths and the other 20 release projects. Check live permissions separately, including outstanding jobs and previously issued records.

The Community candidate used its locked dependencies and Python build requirements independently of Governance.

```sh
export NX_NO_CLOUD=true
yarn install --immutable
yarn nx sync:check
yarn nx run @anarchitecture-community/source:validate-governance-release-gate --skipNxCache
yarn nx run-many -p @anarchitecture-community/source -t validate-release-policy,test-release-policy,test-ci-selection --skipNxCache
```

In the rehearsal, Yarn installed offline with dependency builds skipped. Each of the six consumers resolved the same registry package and all 93 installed files matched the verified 0.4.5 archive. The 24 JS tasks passed with 541 tests. The Python/dbt host passed build, lint, 133 tests and end-to-end checks through its JSON boundary. Python preparation needed PyPI access for `uv-build`. Package checks, 58 release tests and 11 CI selection tests passed locally. Release tests simulated registry operations. No protected workflow ran.

## Decision, execution and rollback

[Community #842](https://github.com/anarchitects/anarchitecture-community/issues/842) closed with the accepted handoff and Johan’s [validated #9 ownership plan](core-backlog.md). Keep release history, original receipts, tags and existing registry artifacts intact.

The file rollback check reversed the exact merged patch in a disposable Git index. It restored [the #849 parent](https://github.com/anarchitects/anarchitecture-community/commit/b36092fb608b02dc3439ddc7b605b54314faa0ee) with tree `ed4e63554b13950df467bc2432ee14c02477cd67`, preserving both SSR fixes. Reapplying it reproduced #850 tree `ebbd8033626a8bab5e0136dc799cfca2c99ad8c0`. No live change was reversed.

If a handoff defect or a competing route is discovered, suspend both routes, preserve receipts and reconcile any writes first. Johan decides on a reviewed revert of #850 and any separately authorized binding reversal. Reverify a single source and keep publication disabled. A revert alone grants no release authority.

Consumers can keep the verified lock, use the 0.4.5 JS fallback or restore [compatible published companions](community-baseline.md#consumers-retained-in-community) with exact 0.4.4. The current six source ranges require `^0.4.5`. Keep Rust at exact 0.0.1. Repeat the CLI and dbt assessments after rollback. Never move a tag or retry a confirmed upload.
