# Governance release readiness

**Johan accepted cutover readiness on 24 December 2026.** Follow the [decision boundaries for #6, #8 and #25](core-cutover.md#decision-boundaries). The dated rehearsals below are evidence for their recorded revisions. Reuse them unless a relevant input changes or a fresh check is mandatory. Community retired its Core release route in [#850](https://github.com/anarchitects/anarchitecture-community/pull/850). Rust Core [0.0.2](https://crates.io/crates/anarchitects-governance-core/0.0.2) shipped through [the original Core workflow](https://github.com/anarchitects/anarchitecture-governance/actions/runs/52104313714). Automatic publication remains disabled.

## Rust Core 0.0.2 preparation

This section records the first Governance release. Use the [shared crates.io procedure](#publish-to-cratesio) for new releases. The original source checks expected no Governance Core tags.

[#25](https://github.com/anarchitects/anarchitecture-governance/issues/25) starts with Rust Core. Nx Release selected 0.0.2 from [the integrated changes through #100](https://github.com/anarchitects/anarchitecture-governance/commit/8f4759123ba723141813874d72d019860236a43a). This adds composed assessment subjects and the shared calculations used by the Node binding. The CLI, Runtime and dbt adapter need matching workspace pins. Their versions stay unchanged. The npm 0.4.6 preview is independent. Leave both npm channels alone.

On a clean checkout with the [workspace prerequisites](../README.md#verify-the-workspace), run the following without publishing credentials. Only the last command needs the public Cargo index.

```sh
export NX_NO_CLOUD=true
yarn nx run workspace-checks:test-release
yarn nx run workspace-checks:preview-release
yarn nx run governance-core-rust:test-cargo-candidate
python3 tools/release/rehearse.py --check-crates-io
```

The no-op check uses cutover commit `9efdbf4`. For the prepared Rust crate the preview replays Nx on `8f47591` and checks the resulting version, changelog, lockfile and downstream pins against the committed change. The only additional manifest edits restrict the destination to crates.io and include the changelog. Cargo packages the checkout directly. Editing its manifest after checkout would invalidate the Git evidence.

The consumer check runs both README examples. The locked dry run checks the exact original manifest, clean Git revision and repository path, then compares the entire transport archive with the qualified crate. A local rehearsal proves the procedure for that checkout only. Repeat on the protected merge before release. The [authorization and recovery requirements](#from-rehearsal-to-an-authorized-release) still apply. The host publisher and source review workflow have no Core upload authority.

## Publish to npm

The [manual npm workflow](../.github/workflows/publish-npm.yml) prepares the two
packages together for [#37](https://github.com/anarchitects/anarchitecture-governance/issues/37).
Each upload needs its own signed tag. Keep the workspace manifests private.

| Package                         | Proposed tag            | Change on `latest` | Preserve `next` |
| ------------------------------- | ----------------------- | ------------------ | --------------- |
| `@anarchitects/governance-core` | `governance-core@0.4.7` | 0.4.4 → 0.4.7      | 0.4.6           |
| `@anarchitects/governance-cli`  | `governance-cli@0.6.6`  | 0.6.1 → 0.6.6      | 0.6.5           |

Nx Release selected these independent versions from the existing 0.4.6
and 0.6.5 tags in a detached, remote-free copy. Conventional Commits and
automatic dependent updates with `preserveMatchingDependencyRanges: false`
give CLI the Core dependency `^0.4.7`. Existing preview consumers can pin
both previous versions for rollback. The registry check retains the
published histories, including the gap before CLI 0.6.5.

1. After review and merge, confirm protected main, integrated CI and compatibility,
   both tag protections per package and the main-only `npm-release` environment.
   In each package's [npm trusted publisher settings](https://docs.npmjs.com/trusted-publishers/),
   confirm only the intended GitHub publisher for `anarchitects/anarchitecture-governance`,
   workflow `publish-npm.yml`, environment `npm-release`. Allow direct publication.
   Separate channel management is unnecessary. Confirm Community has retired its
   upload path and Johan retains recovery access.
2. Select **Publish to npm** on main and **prepare**. The macOS ARM64 build
   checks Node-API, WebAssembly and JavaScript interop and runs the CLI against the candidate
   Core. The isolated Nx dry run removes private workspace metadata, preserves
   the portable entry and notices and inventories both tarballs. Download
   `npm-candidate` and check its README examples, links, license, inventory,
   source, checks and channel changes. Retain the exact archives, record,
   approvals and receipts in restricted storage before the seven-day expiry.
3. Obtain Johan's [tag and publication authorizations](#from-rehearsal-to-an-authorized-release).
   For each approved package, sign the unmodified record with
   `git tag -s --cleanup=verbatim -F release.txt <tag> <reviewed-commit>`.
   Exempt only that tag from creation protection to push it, restore the freeze
   immediately and verify the signature and both rules. Keep history protected.
4. Select **publish-core** on the same main commit. Review the verified tag,
   preparation run and digest before approving `npm-release`. After Core's
   provenance, channel and clean installation pass, use **publish-cli** the
   same way. The protected job reproduces the selected archive with scripts
   disabled and runs Nx's standard npm publisher on `latest`. Keep `next` unchanged.
5. Check each published README, links and install instructions and update #37.
   If anything fails, [reconcile the original operation](#partial-completion-and-recovery).
   Never repeat a successful upload to retry a check. Refresh the predecessor
   versions and channel expectations before a subsequent release.

## Publish to crates.io

The [manual workflow](../.github/workflows/publish-crates.yml) handles one independently versioned package per run. Nx selects the version and changelog in the release PR. Each package retains its own registry identity, release tag, candidate and checks.

| Input     | Package                                                                                     | Tag prefix                 | Checks on the archive and registry install |
| --------- | ------------------------------------------------------------------------------------------- | -------------------------- | ------------------------------------------ |
| `core`    | [anarchitects-governance-core](https://crates.io/crates/anarchitects-governance-core)       | `governance-core-rust@`    | All three Rust README examples             |
| `runtime` | [anarchitects-governance-runtime](https://crates.io/crates/anarchitects-governance-runtime) | `governance-runtime-rust@` | README inventory example                   |
| `dbt`     | [anarchitects-governance-dbt](https://crates.io/crates/anarchitects-governance-dbt)         | `governance-dbt-rust@`     | README extraction and contract enforcement |
| `bitol`   | [anarchitects-governance-bitol](../packages/governance/bitol/README.md)                     | `governance-bitol-rust@`   | Declared team example                      |

### First Bitol release

For `anarchitects-governance-bitol` 0.0.1 only,
[crates.io cannot create the crate through trusted publishing](https://github.com/rust-lang/crates.io/blob/main/src/controllers/krate/publish.rs#L196).
Follow the [same two dispatches and signing procedure](#release-one-crate)
with these first-release differences.

1. Protect `governance-bitol-rust@*`. Preparation requires empty tag and
   registry histories and records `Previous none none`. Review the archive
   and independent README result from `bitol-candidate`.
2. For the authorized upload use Johan’s short-lived `publish-new` token
   restricted to `anarchitects-governance-bitol`. Store it only as
   `CARGO_REGISTRY_TOKEN` in the main-only `cargo-release` environment.
   The publish dispatch expects only the exact signed first tag. After
   review it reproduces the archive, checks the name is still vacant
   and passes the secret only to the final Bitol upload command.
   Existing crates keep their OIDC path with no token fallback.
3. Revoke the creation token and remove the environment secret after use.
   Verify the first publisher (Johan’s crates.io account 453024), digest,
   index, download and clean registry install. The first upload has no OIDC
   receipt. Keep the signed record and run link. If readback fails, check
   the registry before any further action. Never retry a successful upload.

Before a later release, configure the trusted publisher below, replace
the first-release checks with the verified predecessor and switch Bitol
to the existing OIDC upload and provenance verification.

### Publisher setup

For an existing crate, the registry owner configures its trusted publisher with GitHub owner `anarchitects`, repository `anarchitecture-governance`, workflow **`publish-crates.yml`** and environment **`cargo-release`**. Confirm the saved values on that crate before signing. Keep recovery access and verify there is only one active publication path.

The filename is part of registry trust. Replace Core's `publish-core.yml` binding with `publish-crates.yml` before its next release and register dbt independently. A Git rename cannot change crates.io settings. Neither operation authorizes an upload. The [existing agov and Python publishers](host-releases.md) stay in place until their respective migrations. For the architecture release, publish Core 0.0.3 first. Verify its registry install before preparing Runtime 0.0.2. Verify Runtime on crates.io before preparing agov 0.0.3. Each consumer pins its dependencies exactly.

### Release one crate

1. Confirm the signed previous tag, latest non-yanked registry version and checksum for the selected package. The workflow pins that previous release in its `source` job. Refresh only the selected entry when preparing a subsequent version. Check the reviewed manifest, lock, changelog, protected main SHA, successful CI and compatibility runs, owner review on `cargo-release`, and active tag creation, update and deletion rules.
2. Johan dispatches **Publish to crates.io** on protected main, selects the crate and leaves `publish` unchecked. Download the selected `<crate>-candidate` from the successful run. This dispatch never opens environment review.
3. Inspect the archive, README, links, license, notices and clean consumer results. Verify the source, tree, previous release, checks, toolchain, workflow, lock and crate digests in `release.txt`. Retain the record, archive and approvals in restricted storage before the seven-day artifact expires and keep them through the support and recovery period.
4. Obtain Johan's authorization for the exact tag and upload. Use the complete record as the signed annotated tag message with `git tag -s --cleanup=verbatim -F release.txt <tag-from-record> <reviewed-commit>`. Use an authorized creation exception for that tag only. Restore the freeze immediately and verify the tag and both protections. Keep update and deletion protection active throughout.
5. On the same protected commit, select the same crate and dispatch again with `publish` checked. The read-only job verifies the signature and fetches the original artifact using the signed preparation run URL. Confirm the tag, run and digest in its summary before approving `cargo-release`. The upload job repeats the tag, file, Cargo transport, CI and registry checks before authentication.
6. Verify the registry receipt, workflow identity, download, index, checksum, yank status, rendered README and installed examples. Retain the receipt and update the delivery issue and [#37](https://github.com/anarchitects/anarchitecture-governance/issues/37). If a result is inconclusive, [reconcile the original operation](#partial-completion-and-recovery). Never rerun an upload to retry a readback.

## Scope and preflight, 23 December 2026

Private rehearsal for [#6](https://github.com/anarchitects/anarchitecture-governance/issues/6) starts at Governance `174292171fb45e52e2ca4243e942af0058d3930d` (172 tracked files, no local ADR). Both parents of #12 are reachable and the tree matches the reviewed extraction. The new scope covers version calculation, distribution documentation, local archive and registry checks, trust, licensing and recovery. Community, Modeling and Plugins supply read-only references. No runtime, consumer, workflow authorization or registry mutation is in scope.

The manual ADR-0027 transition review checked complete tracked inventories against GitHub main. The 102-file Meta and 1,329-file Community trees match the [architecture inventory](core-extraction.md#architecture-review-23-december-2026) in full, including the 32 Meta and nine Community decisions, duplicate numbers, status records, amendments, referenced guides and policies. The centrally installed skill matches Meta's bundle. No selective activation, signed helper or exception is claimed.

- The [Meta decisions](https://github.com/anarchitects/anarchitecture-meta/tree/30854c1f69b54e57d68073b51ca44e403e9fceac/adr) on landscape, styles, boundaries and composition (0001–0004, 0027), ownership, handoff, tracking and public adoption (0016, 0018, 0019, 0021), the placement amendment (0023) and portable cores (0029) preserve the independent, technology-neutral boundary and JS fallback. The four proposals on enrichment, hierarchy, Archi and layering grant no release authority. Framework, transport, product, service and infrastructure decisions (both 0008s, 0009–0012, 0020, 0022, 0025, 0026) do not establish this library's support matrix.
- 0013 Decision and Zero-major versions require independently derived Nx versions. 0014 maintenance and security and 0015 caching keep live checks uncached and security review separate. 0017's accepted amendment and 0028 Minimum guarantees, Nx-first publication, Profiles and Evidence govern both lines. 0024 sections 1–6 require packaged consumer examples and separately authorized registry inspection. [Community decisions](https://github.com/anarchitects/anarchitecture-community/tree/9285dc5d9a8e96aa9554b7a58e82225b6163e37b/docs/adr) 0001–0003 preserve Core contracts and host boundaries, 0004 and 0007 preserve package docs and version continuity. The SSR, EditorJS and Angular records govern other products.
- [PWG's decision](https://github.com/anarchitects/anarchitecture-meta/issues/96#issuecomment-7885251832) and the [registration landing](https://github.com/anarchitects/anarchitecture-meta/issues/96#issuecomment-7904810131) cover placement. Johan owns compatibility and release authorization. Under the SDLC, ownership and execution-resource rules, private local preparation can proceed. The freeze and the [baseline reset procedure](community-baseline.md#history-and-reset-procedure) remain binding. Reassess changed scope, source, authority or trust. No hosted spend, credential access, public disclosure or release approval follows.

## Decision and continuity

**No release needed.** The move and the [#839 documentation follow-up](https://github.com/anarchitects/anarchitecture-community/issues/839) have no independent version intent. Keep Community as sole publisher under [#842](https://github.com/anarchitects/anarchitecture-community/issues/842). Keep existing consumer manifests and locks. No hosted verification, credentials, signing, tag transfer, channel promotion, ownership change or public visibility change is part of this rehearsal.

| Outcome                        | Evidence and remaining decision                                                                                                                                                                                                                                                                                                                               |
| ------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Canonical ownership            | Meta registered placement. [#7](https://github.com/anarchitects/anarchitecture-governance/issues/7) established parity on the admitted source. Record Johan's cutover decision in [#8](https://github.com/anarchitects/anarchitecture-governance/issues/8), including the exact revision and release authority.                                               |
| Registry ownership and release | [#809](https://github.com/anarchitects/anarchitecture-community/issues/809) remains authoritative for published bytes. The destination has no publisher. Verify the accepted comparison point on protected main and resolve rights, CI, identity and recovery controls before activation. A future release needs its own real change and exact authorization. |
| Consumer adoption              | Preserve [#810 acceptance](https://github.com/anarchitects/anarchitecture-community/issues/810#issuecomment-7809227995) and [#840](https://github.com/anarchitects/anarchitecture-community/issues/840). A repository handoff requires no new package, namespace or installation source. Track future consumer upgrades independently.                        |

### Readback on 23 December 2026

The [input record](community-baseline.json) pins every version by tag, both Git object IDs, archive URLs and digests, signatures' workflow runs, producer and original receipts. Rechecked against Community main `9285dc5`, the [#809 files](https://github.com/anarchitects/anarchitecture-community/tree/9285dc5d9a8e96aa9554b7a58e82225b6163e37b/.release/governance-809) and public registries.

- [npm](https://registry.npmjs.org/@anarchitects%2fgovernance-core) had exactly the 16 mapped versions. `latest` was 0.4.4 (JS reference, 85 files) and `next` was 0.4.5 (portable, 93 files). Both downloads matched retained bytes and SHA-512 integrity. npm 11.21.3's Sigstore verifier validated each SLSA bundle against the GitHub Actions issuer and exact workflow identity. Subject, digest, workflow, ref, resolved commit and invocation matched. The 0.4.5 workflow ran on main at `e7c81fe`. Use the attestation in the absence of npm `gitHead`.
- [crates.io](https://crates.io/api/v1/crates/anarchitects-governance-core) and the [sparse index](https://index.crates.io/an/ar/anarchitects-governance-core) agreed on 0.0.1 alone, unyanked. The download matched the retained SHA-256. All 17 crate and 93 portable npm files matched the #809 receipt by path and digest. Preserve the [producer, staging patch and preparation distinction](community-baseline.md#what-shipped). Crate evidence uses checksums, VCS metadata and receipts. No crate signature is claimed.
- Existing installs continue to resolve `@anarchitects/governance-core@0.4.5`, `@anarchitects/governance-core@0.4.4` or `anarchitects-governance-core = "=0.0.1"` directly from their registries while either repository is private or frozen. Keep the original receipts and tags accessible. Do not copy the archives into a new release, republish them, rename packages or redirect channels to prove handoff.

## Rehearsal

Use the [workspace prerequisites](../README.md#verify-the-workspace) with full Git history, locked dependencies and local Nx. The release checks are uncached. Only the offline guard tests are in the ordinary workspace test. No live readback runs in CI.

```sh
export NX_NO_CLOUD=true
yarn nx run workspace-checks:test
yarn nx run workspace-checks:test-release
yarn nx run workspace-checks:preview-release
COMMUNITY_REPO=../anarchitecture-community yarn nx run workspace-checks:verify-community-history
yarn nx run workspace-checks:qualify-core
yarn nx run workspace-checks:rehearse-release --skipNxCache
```

The history target alone requires a full local Community checkout at the pinned main with all release tags. It reads committed Git objects. The preview excludes uncommitted changes. Synthetic commits, markers and version calculations stay in detached disposable copies without remotes. The workspace retains `release.projects: []`, npm `private: true` and no automatic publication target.

Use `yarn nx run workspace-checks:verify-registries` to check the original published history before the first upload. It needs npm 11.21.3 with bundled Sigstore and network access. The Cargo-only dry run above also needs index access. Neither command needs registry credentials. Treat unavailable metadata, a missing verifier or inconsistent history as inconclusive and stop. Refresh [#4](community-baseline.md#history-and-reset-procedure) and repeat affected checks after any admitted source or registry change.

### Release history and independent versions

All 17 original annotated objects and their peeled commits were reachable in Community. Corresponding Core trees matched the [filtered map](community-history.tsv), including the [first CI-only tag](core-extraction.md). Filtering rewrote IDs and removed workspace changes that influenced Nx. Preserve Community's original tags and signatures there.

The [Plugins comparison](https://github.com/anarchitects/anarchitecture-plugins/blob/77177f95df8d1af1db2fd6cd90779804d6a0398c/tools/testing/rust-release/governance.md) needs two distinct checks here.

1. With full Community history at producer `38ff785`, Governance's Nx 24.1.1 release policy and only Core in scope at its original path, the dry and materialized previews selected 0.4.4 → 0.4.5. The [historical release notes](https://github.com/anarchitects/anarchitecture-community/releases/tag/governance-core%400.4.5) matched after excluding the title date and preparation footer, with a single trailing newline. SHA-256 was `e0e28163b77b1a777a23f95bb7c3e0dd0e25356044a43e5044e5e417c20b8e60`. The filtered commits alone lost the historical bump because workspace changes were omitted.
2. Using the filtered tip `eefa240` as both comparison points wrongly included earlier Governance setup from the other parent, including `df137e3`. Nx proposed 0.4.6 and 0.0.2 with no package changes. Reject both. The rehearsal verifies the imported tree and ancestry, then models local comparison markers for the two current versions at **the integrated #12 merge `1742921`**. This excludes pre-import work. It refuses existing destination release refs. These scratch markers carry no historical signature or release authority. Johan accepted this mapping for the first post-cutover calculation. Verify it in the protected checkout and retain original source IDs. Never push these synthetic tags. Use real authorized destination tags for subsequent releases.

| Nx input                                                                            | npm                           | Cargo     |
| ----------------------------------------------------------------------------------- | ----------------------------- | --------- |
| Integrated baseline, simulated #6 build commit and synthetic build-only Rust change | unchanged                     | unchanged |
| Synthetic npm feature                                                               | 0.4.6                         | unchanged |
| Synthetic Rust fix                                                                  | 0.4.6 suggested for dependent | 0.0.2     |
| Synthetic breaking npm feature                                                      | 0.5.0                         | unchanged |

These are test results, never a requested version plan. Apply Conventional Commits separately per project. At zero major, features and fixes advance patch and breaking changes advance minor. Preserve `governance-core@{version}` and `governance-core-rust@{version}`. Review the actual affected set because npm embeds the private Node-API bridge. A dependent suggestion alone grants no permission to release npm. Keep the bridge at 0.0.0 and exclude all companions from publication unless specifically selected. No initial release logic applies.

The [Modeling VersionActions pattern](https://github.com/anarchitects/anarchitecture-modeling/blob/95d83d26d8b492f246beb1044d8bd7c1cbc6e07a/tools/release/cargo-version-actions.cjs) replaces Community's first-version-only check. Nx calculates each version and project changelog, then writes both in scratch and compares the results. Cargo refreshes its lock offline. Only the exact Core entry may change, and frozen metadata must resolve again. Revisit the adapter if local dependencies, version ranges or manifest structure change.

## Artifact and disclosure review

The local qualification passed immutable Yarn install, Nx sync and format checks, Oxlint, seven workspace and readback tests, 164 Vitest tests, five Rust integration tests and a doctest. The installed portable package passed the 330-export and 43-case checks with callback tracing, addon failure handling and JS fallback. Linux selection was simulated on macOS. We also ran the revised examples offline against the verified downloads of both npm versions and the original crate using a test-only Cargo patch. These checks cover existing bytes. Inspection of the next registry render remains open.

Two fresh macOS ARM64 builds of this working tree, with Nx cache bypassed, produced identical SHA-256 values. The addon previously embedded its random build path. Its Mach-O install name is now `@rpath/governance-core.node`. Reproduce with two runs of `rehearse-release --skipNxCache` and compare the reported private input hashes on the same host, toolchain and checkout. Cargo records the checkout and dirty state, so a new revision changes the crate. These measurements are private test evidence only.

| Private input            | SHA-256                                                            |
| ------------------------ | ------------------------------------------------------------------ |
| Native addon             | `c517b11b8bcd19fc78ac2abbf76eb112c073f1a833e2b71f55938b718446ff09` |
| Portable npm, 93 files   | `c3910733e889ee49875c16046f0ed8140319a1e322fc1dcc497d794733229a87` |
| Semantic crate, 17 files | `0b173912e42a10a32454ababd3e8b4c5e2682eafc8048cfef9fd69a3d01b8573` |

The [npm example](../packages/governance/core/README.md) printed `package:api` and `dependency` with and without addons. The [crate example](../packages/governance/core/rust/README.md) printed `2 findings`. Both ran from installed or extracted package instructions in clean consumers. Only the harness substitutes local bytes. Staging retains the README unchanged. The public [support tracker](https://github.com/anarchitects/anarchitecture-community/issues) and [crate API](https://docs.rs/anarchitects-governance-core/0.0.1/anarchitects_governance_core/) returned HTTP 200 without authentication. Package repository metadata anticipates Governance. Keep Community support until a working public destination is agreed. Check the npm homepage, repository and directory, support links, docs.rs version, package pins and channel text at the real release. A private repository link is insufficient for public support.

- Both local packs preserve Apache-2.0 and Optimalist BV and contributor attribution. Published 0.4.4 lacks separate LICENSE and NOTICE files. Published 0.4.5 and 0.0.1 include both with the original 474-byte NOTICE. Preserve all originals and refer historical notice questions to the rights holder.
- The npm tarball contains JS, declarations and maps, three host modules and one addon. There are no npm runtime dependencies. The crate contains its ten Rust source files, manifests, lock, VCS metadata and documentation. No Node bridge ships in the crate. The [notice collector](../tools/governance-cargo/notices.py) walks the frozen macOS normal and build graph and checks all 87 external crate archives against Cargo.lock. It includes the available license and notice texts, including MIT, Apache-2.0, Unicode-3.0, ISC and Zlib material, in the npm NOTICE. Five pinned napi-rs crates omit their license files. The [supplement](../tools/governance-cargo/napi-rs.LICENSE) matched the repository LICENSE at [3aec61f](https://github.com/napi-rs/napi-rs/blob/3aec61ffbbb72d9da45dbd2a7b84dfb8aef3836b/LICENSE), [7c3a649](https://github.com/napi-rs/napi-rs/blob/7c3a64925749715400e29d51c36395a9d4ed3783/LICENSE) and [d9cb526](https://github.com/napi-rs/napi-rs/blob/d9cb526c15e63ba30e06b4d169068c9854180595/LICENSE). Review changes in dependencies, targets and generated code before reuse.
- A limited pattern scan of working files and local Git log patches found no common npm, GitHub, AWS key or private-key markers. The five inspected archives had no such markers or local home and temporary path prefixes. This does not certify secrets or redistribution rights. Before disclosure review all reachable objects, personal author data, messages, fixtures, private references, agent/tool files, security findings, generated JS, linked Rust/toolchain material, transitive notices and rights to imported contributions. Record the approved visibility, revision and exclusions with Johan and the applicable owners. Keep the repository private meanwhile.

## Review after #17, 23 December 2026

**Johan accepted the first comparison point for both lines.** Use integrated import `174292171fb45e52e2ca4243e942af0058d3930d` (tree `fa6b708a325046ec87a63372319c2b71e886a1fc`) for npm 0.4.5 on `next` and Cargo 0.0.1. The [source check](../tools/release/source.mjs) pins the integrated tree and the full [Community evidence](community-baseline.json) by digest. It rejects shallow history, missing ancestry and existing destination release tags. Recheck on protected main with all refs before first use. Community retains the original objects. The decision covers comparison only.

The architecture review above still applies. The 41 ADR files and installed preflight bundle matched the reviewed inputs. The change adds read-only CI attribution, offline review signatures and partial readback evidence to the private rehearsal. It leaves the accepted Community controls in place. Meta ADR-0028's minimum guarantees still require an authorized controller, a release record and a receipt for a real operation.

### What the checks established

- [#17](https://github.com/anarchitects/anarchitecture-governance/pull/17) merged as `f75a5ea8952d3c2198d2151e0760ce2a28dd6ce7`, tree `2a1a8e7e6d2e4cdc22720c70316cb787fb821771`. [Main CI, attempt 1](https://github.com/anarchitects/anarchitecture-governance/actions/runs/51429946178/job/158919963035) passed. The local source check initially blocked on unprotected main. It passed against the same SHA, tree and job after [classic protection was applied and verified](https://github.com/anarchitects/anarchitecture-governance/issues/6#issuecomment-8008003270). No new hosted job ran.
- The [PR check](https://github.com/anarchitects/anarchitecture-governance/actions/runs/51429467897/job/158918287804) and integrated run confirmed the required check name `main` and GitHub Actions app ID `15368`. Main requires an up-to-date PR, that check, verified signatures and resolved conversations. Stale approvals are dismissed. Johan is the only named updater and remains responsible for review and manual merge. No second approval is required. Protection covers administrators, with no PR or force-push bypass allowances. Force pushes, deletion and auto-merge are disabled.
- The [manual source workflow](../.github/workflows/release-review.yml) runs only on protected Governance main. It uses pinned actions, read-only permissions and full history. It installs no workspace dependencies and has no publishing identity. A skipped job supplies no evidence. Its concurrency group covers this repository alone. It cannot exclude a concurrent Community publisher. The protection flag alone cannot establish branch policy, tag restrictions, reviewer settings or controller trust.
- The Nx preview selected neither line. All 17 original tag mappings and the 0.4.5 changelog matched again. The registry check verified both npm archives and attestations, the crate and sparse index, and unchanged channels. It now reports each verified unit even if another check fails, exits unsuccessfully with unresolved units and never queues a retry.
- Two uncached pack runs in a disposable macOS ARM64 clone reproduced the same record. An ephemeral fixture key signed the first and verified against the second. Both the 93-file npm pack and 17-file crate passed installed checks. The copy had its own synthetic commit. This exercise supplied neither Johan's signature nor evidence for a merged candidate.

### Review a private rehearsal

Use the [rehearsal prerequisites](#rehearsal) in a clean, trusted checkout. Keep release credentials and private keys off the build host. Run the first command for an offline review. The second command separately reads GitHub through an authenticated `gh` CLI and requires protected main. To include that exact CI evidence in a record, set `CORE_REVIEW_MAIN=1` for both preparation and verification. Offline records explicitly have `ci: null`.

```sh
yarn nx run workspace-checks:review-release --skipNxCache
yarn nx run workspace-checks:verify-release-ci
```

The [review tool](../tools/release/review.mjs) writes `dist/release-review/<sha256>.json` with empty release and mutation sets. It repeats the Nx no-change calculation and records the source, baseline, locks, tool versions, pinned channels, both input and repack digests, npm integrity, every file digest and the staging changes. A null staging digest means removal of the crate's VCS file in scratch. The private input must contain clean VCS evidence for HEAD. A bump, dirty source or unexpected staging change stops the review.

For an authorized rehearsal review, independently confirm the reviewer's public key and keep the OpenSSH allowed-signers file outside the checkout. The reviewer inspects the exact bytes and signs separately using the namespace `anarchitecture-governance-rehearsal`. Supply the detached signature, never the private key. The verifier regenerates the record and checks the signature over those bytes for principal `vrxj81`.

```sh
CORE_REVIEW_SIGNERS=/absolute/path/to/allowed_signers \
CORE_REVIEW_SIGNATURE=/absolute/path/to/record.json.sig \
  yarn nx run workspace-checks:verify-release-review --skipNxCache
```

These files are local evidence. Retain the reviewed record, signature, independent signer reference, inputs and check receipts in restricted storage for the support and recovery period. The rehearsal namespace grants no authority to tag, publish, change trust, disclose or recover. No real signing identity or retention location has been provisioned here.

### Disclosure review after #17

The merged base had 191 tracked files, including 26 under `.agents`, `.codex` and `.nx`. A limited pattern scan covered all 1,243 Git objects reachable from local refs (84 commits, 560 trees, 599 blobs), the three retained downloads and the two private input archives. It found no matching common token, private key, embedded HTTP credential or home-directory patterns. Git history included five distinct author or committer addresses. Twelve blobs matched email patterns and 26 linked to Governance, Meta, Modeling or Plugins. Both new packs reference Governance. Review those references and author data before disclosure. Repeat against the proposed visibility revision and all hosted refs, including material absent locally. The scan does not establish confidentiality or permission.

Johan confirmed that the root MIT field came from Nx workspace creation and selected Apache-2.0 as the Anarchitects default. The root manifest and [license](../LICENSE) now match Core. The [workspace notice](../NOTICE) preserves attribution. The package notices, third-party terms and published archives are unchanged.

1. Check imported contributions, the agent and tool files, fixtures, linked native code and the [third-party review](#artifact-and-disclosure-review). Record public support URLs, exclusions and the approved source revision separately.
2. Repeat the [disclosure review](#development-dependencies-and-disclosure-after-19) against the final revision and check for new GitHub alerts. The [#20 readback](#private-release-controls-after-20) covers the earlier development findings.
3. Johan accepted the [public transition](#public-transition-before-cutover) and [protected rehearsal](#verified-rehearsal-at-23) for #6. Apply the remaining [production controls](#from-rehearsal-to-an-authorized-release) at the next genuine release under #25.

## Protected source and release tags after #18

On 23 December 2026 the required [GitHub Actions `main` check](https://github.com/anarchitects/anarchitecture-governance/actions/runs/51435472218/job/158938998448) from app 15368 passed on `3cdb67f`. Johan merged [#18](https://github.com/anarchitects/anarchitecture-governance/pull/18). GitHub verified the signature on `c6e147de8436c935872dca047f28990ef63f3d9a`. Its tree `deb4755ec42639ca1ac6930868e0af129276d925` matched the PR head. The [integrated job](https://github.com/anarchitects/anarchitecture-governance/actions/runs/51440444909/job/158956099132) passed, and the branch controls still matched the [protection record](https://github.com/anarchitects/anarchitecture-governance/issues/6#issuecomment-8008003270).

On that clean protected revision, `verify-release-ci` and an uncached `review-release` with `CORE_REVIEW_MAIN=1` passed. The unsigned private record had SHA-256 `d59e41295cca4a8c7722100d799056d2e7a939c350acf543b3c2e0c4daad9cb5`. It bound both unchanged package lines to the accepted comparison point, the merged source and CI attempt 1. No release or mutation was selected.

### Core tag rules

The initial readback found no destination rulesets and no tags under either Core prefix. The [read-only verifier](../tools/release/tag-protection.mjs) stopped on the missing history rule. On 23 December 2026, Johan authorized both rulesets. After activation, GitHub API readback and the uncached verifier confirmed both protections and found no matching tags. No test tag was created.

| Repository ruleset                                                                                                           | Required protection                                                                                         |
| ---------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------- |
| [`governance-core-tag-history` (30365437)](https://github.com/anarchitects/anarchitecture-governance/rules/30365437)         | Block updates and deletions continuously, including during creation of a new release.                       |
| [`governance-core-tag-creation-freeze` (30365442)](https://github.com/anarchitects/anarchitecture-governance/rules/30365442) | Block creation during the handoff. Keep the freeze until an exact release and its tag have been authorized. |

Both are active on exactly `refs/tags/governance-core@*` and `refs/tags/governance-core-rust@*`, with no exclusions or bypass actors. Leave unrelated tags and Community's historical tags alone. Use the existing maintainer CLI session for this check. [GitHub omits bypass information without ruleset write access](https://docs.github.com/en/rest/repos/rules#get-a-repository-ruleset). An omitted list fails verification. Keep the manual CI workflow read-only.

```sh
NX_NO_CLOUD=true yarn nx run workspace-checks:verify-release-tags
```

This uncached check covers the period before the first Governance release. It reads both repository rules and queries GitHub for matching refs independently of local tags. Before the first authorized tag, resolve the exact creator and tag, limit any exception to creation of that tag, retain immutable history protection and restore the freeze immediately. Reconcile the new tag object and peeled commit with the signed record before replacing the empty-history check. Never test protection by pushing a dummy tag.

### Private publisher environments

Governance had no GitHub environments. Modeling's public `npm-release` and `cargo-release` environments allow only the `main` branch, require Johan's review, allow his own dispatch to be reviewed by him and disable administrator bypass. [GitHub's environment API documentation](https://docs.github.com/en/rest/deployments/environments) limits required reviewers on the current Team plan to public repositories. A main-only environment would omit that approval.

Johan chose to make Governance public before cutover. Keep publishing disabled and use the [public transition sequence](#public-transition-before-cutover) after final disclosure clearance.

## Development dependencies and disclosure after #19

[PR #19](https://github.com/anarchitects/anarchitecture-governance/pull/19) merged at `22692c118597f3233f4d54c7f3e3b125ce8485df`. The [integrated CI run](https://github.com/anarchitects/anarchitecture-governance/actions/runs/51443298592), protected source check and both tag rules passed. The manual preflight found the same 41 Meta and Community ADRs and unchanged preflight bundle. This follow-up applies ADR-0014's security and evidence requirements to the destination workspace. Core source, Community's frozen inputs and published versions remain unchanged.

### Dependency review

The 23 December 2026 [Dependabot snapshot](https://github.com/anarchitects/anarchitecture-governance/security/dependabot) covered 13 development alerts, including two critical and one high. Comparing every resolved version against the 13 GitHub ranges with the locked semver library reproduced all 13 matches on the merged lock and zero on the proposed lock. This comparison covers those ranges only.

| Tool                                                                                                                        | Alerts         | Proposed resolution                                                                                                     |
| --------------------------------------------------------------------------------------------------------------------------- | -------------- | ----------------------------------------------------------------------------------------------------------------------- |
| [Vite](https://github.com/advisories/GHSA-p4f5-76q4-ffq7)                                                                   | 3, 4, 7–11, 16 | 8.1.7 for both the workspace and Vitest, replacing 8.0.9 and the separate 7.3.8 test dependency                         |
| [Vitest](https://github.com/advisories/GHSA-5xrq-8626-4rwp) and [mocker](https://github.com/advisories/GHSA-qxg6-89mg-rqv8) | 2, 5, 6, 12    | 4.1.12 with the matching V8 coverage plugin                                                                             |
| [minimatch](https://github.com/advisories/GHSA-3924-r96c-gp9w)                                                              | 1              | Redirect only the exact 11.0.8 request from Nx and Devkit 24.1.1 to the existing 11.0.21 resolution. Leave 3.1.5 alone. |

The Vite change incorporates [Dependabot #13](https://github.com/anarchitects/anarchitecture-governance/pull/13). Its [failed job](https://github.com/anarchitects/anarchitecture-governance/actions/runs/51389402219/job/158779723258) rejected the `deps-dev` PR title scope before Core tests. See the [integration result](#private-release-controls-after-20). When upgrading Nx, remove the temporary minimatch resolution once the upstream pins no longer need it. Verify with `yarn why minimatch`, immutable installation and the workspace tests.

These tools run during development and packaging. None is a declared Core runtime dependency. Vite changed three generated JavaScript files, so the [updated package comparison](core-parity.md#toolchain-requalification-for-6) matters even though no runtime source changed. No update to a published archive or channel is requested.

### Repository material

- The [initial checkout](https://github.com/anarchitects/anarchitecture-governance/commit/2f6774663b36927bb267dcc3c00a948791544c95) supplied 26 files under `.agents`, `.codex` and `.nx`. Against the [upstream generated files](https://github.com/nrwl/nx-ai-agents-config/tree/48863b4cd9216e2afe876eca49253c1d11647c45/generated), 18 skill files matched directly and five after Oxfmt. The Codex agent file matched. Its server configuration uses the workspace Nx command. The pipeline matches the Nx 24.1.1 template with `build` selected. The [Nx notice](../tools/nx.LICENSE) matches both the [upstream license](https://github.com/nrwl/nx-ai-agents-config/blob/48863b4cd9216e2afe876eca49253c1d11647c45/LICENSE) and installed Nx license. Core package notices are unchanged.
- The private review fetched both advertised branches and 12 PR refs into an isolated repository. The limited scan covered 93 commits, 572 trees and 622 blobs, including nine commits outside main. It also checked the three historical packages and both local inputs. No common token, private key, embedded HTTP credential or home-path pattern matched. Five author or committer addresses and 33 blobs linking to Anarchitects repositories warrant review. The current tree includes the security contact and synthetic fixture addresses.
- Before disclosure, review author and contributor permissions, private references, CI metadata, support routes and native redistribution evidence with the applicable owners. Repeat the checks against the actual visibility revision and then-current refs. This scan excludes issue and PR conversations, Actions logs and artifacts. No disclosure approval follows.

## Private release controls after #20

On 23 December 2026 [PR #20](https://github.com/anarchitects/anarchitecture-governance/pull/20) merged at `e575cfd0be414cd5950d1b018f5334a5038594f3`. Its tree `ad9a134d8dd213dec3d1e398a2d3addec497fc68` matched the reviewed head. [Integrated CI, attempt 1](https://github.com/anarchitects/anarchitecture-governance/actions/runs/51446262988/job/158976077500) passed. GitHub marked all 13 [development alerts](https://github.com/anarchitects/anarchitecture-governance/security/dependabot) fixed, with none open or dismissed. [#13](https://github.com/anarchitects/anarchitecture-governance/pull/13) closed without a separate merge.

Two uncached `review-release` runs with `CORE_REVIEW_MAIN=1` on clean main produced the same unsigned record, SHA-256 `618c38851e039c1f4dbde69a5dea0dd25594418c30baecdf7f3ab4aa46d86aa6`. Both release and mutation lists were empty. The private npm archive matched the [requalified bundle](core-parity.md#toolchain-requalification-for-6). The original tag mapping, changelog, registry versions, channels, three downloads and both npm attestations verified again.

### Private GitHub check after #20

The [preflight inventory](#scope-and-preflight-23-december-2026) still matches Meta `30854c1` and Community `9285dc5`. The 200-file Governance tree adds no local ADR. Under Meta ADR-0015 and ADR-0028, use an uncached [maintainer check](../tools/release/controls.mjs) for the private repository before the first release. Run it from a trusted checkout at the current integrated revision with the existing authenticated GitHub CLI. Only offline fixtures run in ordinary CI.

```sh
NX_NO_CLOUD=true yarn nx run workspace-checks:verify-release-controls --output-style=static
```

The command reports independent results and exits unsuccessfully on any missing or mismatched control. Keep the report with the revision under review. Repeat it after changes. A visibility change, controller exception or first release requires reconciliation with this private profile.

| Readback      | Result at `e575cfd`                                                                                                                                                                                                                                                                          |
| ------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Source and CI | The integrated job succeeded at the exact commit and tree. The final branch query still pointed at that commit.                                                                                                                                                                              |
| Main          | The private repository required PRs, strict `main` from GitHub Actions (15368), signatures and resolved discussions. Stale reviews were dismissed and administrators were covered. Only Johan could update main. No PR or force-push bypass, auto-merge, force push or deletion was enabled. |
| Tags          | Both [rules](#core-tag-rules) passed. Neither package had a destination tag.                                                                                                                                                                                                                 |
| Environments  | **Blocked.** Governance returned zero environments. The same environment checks passed against Modeling's `npm-release` and `cargo-release`. Each selects only branch `main`, names Johan as the sole required reviewer, allows his own dispatch and forbids administrator bypass.           |

The organization still uses GitHub Team. [GitHub limits required reviewers on that plan to public repositories](https://docs.github.com/en/actions/reference/workflows-and-actions/deployments-and-environments#required-reviewers). A passing configuration check alone cannot show that a reviewer actually approved a job, a controller is trusted, a registry binding works or Community publication has stopped. Those checks need separately authorized evidence.

## Public transition before cutover

On 24 December 2026 Johan validated the [clearance and public readback](core-disclosure.md) for [#22](https://github.com/anarchitects/anarchitecture-governance/pull/22) at `f2dad36284ee893d3f0f8a1012be2a359c24b121`. The [integrated job](https://github.com/anarchitects/anarchitecture-governance/actions/runs/51525908082/job/159240476198), main protection and both tag rules passed after conversion. The repository, Core directory and support links were accessible without authentication. Both package manifests still prevent publication. Nx release selection remains empty.

| Environment   | GitHub ID   | Only deployment branch | Required reviewer |
| ------------- | ----------- | ---------------------- | ----------------- |
| npm-release   | 31982897252 | main                   | vrxj81            |
| cargo-release | 31982912694 | main                   | vrxj81            |

Both environments allow Johan to review his own dispatch and disallow administrator bypass. The public verifier checks these settings and the exact integrated source. Use the explicit public configuration. The original default still expects private visibility.

```sh
NX_NO_CLOUD=true yarn nx run workspace-checks:verify-release-controls:public --output-style=static
```

### Rehearse both environment approvals

The [manual workflow](../.github/workflows/release-review.yml) defaults to source review only. The optional rehearsal adds two jobs after the source check. Each has empty token permissions and only prints the revision. Neither checks out source, invokes an action, references secrets or requests OIDC. [GitHub still requires reviewers with deployment creation disabled](https://docs.github.com/en/actions/how-tos/deploy/configure-and-manage-deployments/control-deployments).

1. After merge, check out the current protected main revision, confirm integrated CI and run the public verifier. Obtain authorization for one manual run with three jobs. Do not start during a conflicting release operation.
2. Johan dispatches **Review release source** on `main` with `rehearse_approvals` selected. Confirm the run SHA and successful source job. Check that both jobs wait for review. In GitHub, review both environments for this rehearsal only. Never bypass a gate. Cancel on unexpected code, missing protection or a moved branch.
3. After success, set `CORE_REVIEW_RUN_ID` to the numeric Actions run ID and run the uncached [receipt check](../tools/release/approvals.mjs) from the same revision.

```sh
NX_NO_CLOUD=true CORE_REVIEW_RUN_ID="${CORE_REVIEW_RUN_ID:?Set the Actions run ID}" \
  yarn nx run workspace-checks:verify-release-approvals --output-style=static
```

The check revalidates public controls, all three jobs and their steps, the dispatcher and the [review history](https://docs.github.com/en/rest/actions/workflow-runs#get-the-review-history-for-a-workflow-run). Each current environment ID must appear exactly once in Johan's approvals. GitHub reports reviews per run, so a rerun cannot establish which attempt was approved. Stop on failure or missing evidence. Use a fresh authorized dispatch if needed. Retain the successful output, run link and observation of the waiting jobs with the restricted #6 evidence.

This proves only the rehearsal. Keep the workflow out of trusted publisher bindings. The [local dry run](../tools/release/rehearse.py) requests npm provenance without producing an attestation. Before authorized publisher activation under #25, verify the release controller, signer, exact bindings and recovery access while excluding concurrent publication. Require `NPM_CONFIG_PROVENANCE=true` on the protected Nx npm publish step. Check actual distributed provenance at the next genuine release.

### Verified rehearsal at #23

On 24 December 2026 [integrated CI](https://github.com/anarchitects/anarchitecture-governance/actions/runs/51529129809/job/159250969230) passed on `58c12fc603adf380286c54b15ae89762e6b39900`. In [run 51529394539](https://github.com/anarchitects/anarchitecture-governance/actions/runs/51529394539), both environment jobs waited for Johan's review and succeeded on the first attempt. The approval receipt matched the protected source and CI job. GitHub reported zero deployments.

Johan validated the separate signed packaging rehearsal. The uncached verifier reproduced both archives and the signed record byte for byte with the original build umask `022`. A build under `077` changed 89 npm archive permissions and correctly failed signature verification despite identical file contents. Match the build settings when reproducing a record. Protect signer files separately. The rehearsal selected no release and established no production signing authority.

### Inspect a candidate with publication disabled

The [controller](../tools/release/controller.mjs) covers the first proposed release after the Community baseline. It cannot tag, publish, request OIDC or retry an upload. No workflow invokes it with a real candidate. The existing [workspace suite](../tools/release/controller.test.mjs) uses disposable signing keys, synthetic packages and offline readbacks. Run `yarn nx run workspace-checks:test --skipNxCache` to exercise it. No actual version change is needed.

The [architecture review](#scope-and-preflight-23-december-2026) still applies to local preparation. Meta and Community remained at the same revisions. The implementation follows [Community's separation of approval and artifact checks](https://github.com/anarchitects/anarchitecture-community/blob/9285dc5d9a8e96aa9554b7a58e82225b6163e37b/tools/release/execution.mjs) and [Modeling's separation of candidate and publisher](https://github.com/anarchitects/anarchitecture-modeling/blob/95d83d26d8b492f246beb1044d8bd7c1cbc6e07a/.github/workflows/publish.yml). Exact archive verification is needed because an environment approval alone does not identify the bytes.

For a future authorized inspection, use a clean, trusted integrated checkout. Keep the candidate in a separate directory. Supply an independently approved OpenSSH allowed-signers file outside both trees. The inspection reads public registry history and GitHub controls via the existing checks. Never provide publishing credentials or run candidate code. The current unchanged private inputs and rehearsal signature cannot pass.

```sh
NX_NO_CLOUD=true CORE_INTAKE_DIR="${CORE_INTAKE_DIR:?absolute candidate directory}" \
  CORE_INTAKE_SIGNERS="${CORE_INTAKE_SIGNERS:?absolute allowed-signers file}" \
  yarn nx run workspace-checks:inspect-release --output-style=static
```

The directory contains only `record.json`, `record.json.sig` and the selected archives (`npm.tgz`, `cargo.crate` or both). The detached signature covers the exact UTF-8 bytes of `JSON.stringify(record, null, 2)` plus one newline for principal `vrxj81` in the separate `anarchitecture-governance-intake` namespace. Use the [fixture](../tools/release/controller.test.mjs) for the complete field layout.

- Set `schema` to 1, `operation` to `inspect-core-candidate` and `mutations` to an empty array. Bind `source` and `ci` to the exact protected revision, tree, comparison point, run, attempt and job. Pin `distTags` to both pre-release channels.
- Select only `npm` and/or `cargo` in `packages`. Each entry binds name, previous and proposed versions, tag, environment and archive SHA-256. npm also binds SHA-512 integrity and the intended channel. Nx remains the version authority. The controller checks the committed version and guards against reuse of the admitted versions.
- The [archive reader](../tools/release/inspect-archive.py) checks identities, required files, portable npm staging, Cargo source metadata and exact VCS revision without extracting files. The result always has `publishable: false` and no mutations. A future production path still needs verified preparation, transport equivalence, provenance, immutable retention, release and publication decisions and the protected registry bindings below.

After a partial result, keep the original candidate digest. The initial comparison intentionally stops once registry history changes. Use `recoveryReport` with the retained inspection result and independently verified observations. Each observation carries the original record digest and exact package fields. Missing evidence remains pending. Duplicate or conflicting evidence stops that unit while preserving confirmed results on the other line. The report never schedules a retry. Live post-release observation collection and authorized recovery remain outside this inspection.

## From rehearsal to an authorized release

Apply this section to [the next genuine release](https://github.com/anarchitects/anarchitecture-governance/issues/25). Canonical handoff requires retiring Community’s Core publishing authority without activating Governance publication.

Follow [Meta ADR-0028](https://github.com/anarchitects/anarchitecture-meta/blob/30854c1f69b54e57d68073b51ca44e403e9fceac/adr/0028-release-and-publication-lifecycle.md) and retain the accepted Community controls until explicitly reconciled. The following are activation requirements. Local evidence does not establish hosted protections.

1. **Prepare the change.** After cutover, check the selected history, registry state and maintenance eligibility. Use the independent Nx preview and review a PR containing the generated versions, changelogs, lock updates and corresponding consumer instructions. Bind to the exact merged SHA and tree. Qualify again without publish permissions, including CI attribution and the native and fallback checks. Resolve companion effects and record intentionally excluded outputs. Never reuse a dirty pack or an unchanged version as a candidate.
2. **Freeze the evidence.** Adapt [Community preparation and readback](https://github.com/anarchitects/anarchitecture-community/tree/9285dc5d9a8e96aa9554b7a58e82225b6163e37b/tools/release) and [Modeling candidate checks](https://github.com/anarchitects/anarchitecture-modeling/tree/95d83d26d8b492f246beb1044d8bd7c1cbc6e07a/tools/release). Record repository, source/tree and baseline IDs, selected and dependent packages, previous and new versions, changelogs, tags, channel before/after, locks and toolchain, exact staging delta, file list and hashes, archive SHA-256 and npm integrity, checks and run IDs, license review, provenance identity, intended mutations and recovery limits. Sign the immutable record through the agreed trusted identity. Verify the signature and signer independently, review the digest and bind Johan's release/tag and separate publication decisions to it. Keep the signed record, review links, archives, receipts and recovery decisions in durable restricted storage for the support and recovery period. The private rehearsal signature cannot authorize these operations.
3. **Prove the transport.** The installed Nx publisher dry-ran against an isolated packageRoot with scripts disabled, a deliberately invalid registry and an explicit test channel. Repacking compared every staged npm file after removing privacy in scratch. Cargo scratch staging permits crates.io alone. Repacking compares the normalized manifest, sources, lock and documentation, with regenerated manifest files and no original Git metadata in the temporary repack. That 16-file repack cannot stand in for a provenance-bearing candidate. For a real release prepare from the recorded checkout, preserve VCS evidence, prove the exact reviewed staging delta and verify the actual transport reproduces approved content and metadata. Stop on any unexplained difference. Use Nx Release's standard npm publisher and Cargo's locked crate route. Keep credentials away from preparation, candidate code, build scripts and installation. If the protected transport cannot meet these conditions, leave it disabled.
4. **Bind and authorize.** With explicit owner approval, serialize activation and confirm Community can no longer publish Core. Check registry owners, protected branch, tag rules, pinned trusted controller revision and protected environments. Bind only the two exact package identities to `anarchitects/anarchitecture-governance` and their approved workflow filenames and environments. Verify the actual installed bindings and rollback access before use. For [npm trusted publishing](https://docs.npmjs.com/trusted-publishers/), verify repository metadata, hosted runner and provenance eligibility, including public source visibility for automatic provenance. Use [crates.io short-lived identity](https://github.com/rust-lang/crates-io-auth-action) for the existing crate. Grant OIDC only to the protected publishing step or job. Never copy a Community token. No live identity, environment or trust exchange was configured or exercised here.
5. **Execute and confirm.** Immediately recheck the record, exact source, CI, permissions, history, channel and absence of conflicting versions under the publication lock. Create only authorized signed release refs and record their object and commit IDs. Publish only approved units. Read back the registry metadata, download bytes, hashes, signatures and provenance where applicable, including the actual workflow and commit. Verify crate index and yank state. For each authorized release inspect its rendered registry README and run its published install and quick start in a fresh consumer before recording #839 completion.

### Partial completion and recovery

Stop on a timeout or mismatch. Preserve logs, source and the original signed evidence. Reconcile each package independently using public registry and channel readback. A verified upload is complete even after a failed job. Never upload it again. A missing observation is pending, including during index propagation. Re-read before considering any action. Duplicates, unexpected units, wrong hashes, conflicting tags and wrong provenance require investigation. Only a confirmed absent operation can proceed under a bounded owner decision covering the remaining unit and unchanged candidate. Record the new receipt against the original. Never force a tag, overwrite bytes, promote a channel, yank or unpublish as automatic recovery.

If handoff stalls, follow the [cutover rollback decision](core-cutover.md#decision-execution-and-rollback). A later publication failure does not return authority to Community. Consumers can keep the previously verified lock, use exact npm 0.4.5 with JS fallback, or restore [the 0.4.4 rollback set](community-baseline.md) with its compatible dependents. Rust consumers can retain exact 0.0.1. Any registry correction, binding reversal, visibility change or replacement version needs its own applicable decision.
