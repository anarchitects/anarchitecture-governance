# Governance Core parity

**Local result on 23 December 2026 — passed.** Johan accepted the local parity result for #7 before PR submission. Community main resolved to `9285dc5` immediately before and after the final run. All five configurations passed on both macOS ARM64 and Linux x64. The candidate matched the published implementation on each lane, including the six consumer paths, Python handoff and Nx probe. No baseline reset was necessary.

See the [#6 toolchain requalification](#toolchain-requalification-for-6) for the later Vite build and its separate package comparison.

## Scope and preflight, 23 December 2026

[Issue #7](https://github.com/anarchitects/anarchitecture-governance/issues/7) qualifies the extraction from Community. Only private verification code, test fixtures and evidence change here. Community retains the source, six Node consumers, dbt host and fixtures under [#842](https://github.com/anarchitects/anarchitecture-community/issues/842). Plugins packages are external, published inputs to a compatibility probe. No changes to either upstream, production overrides, disclosure, publisher activation or hosted CI spend.

Manual ADR-0027 transition review on the merged #14 tree `56f261f2a2ff27f6d3b7c09b13ef1d84b15cebd5` (181 tracked files, no local ADR). Verified the installed skill against Meta. Refreshed the complete trees and governing sources against GitHub main. The 102-file Meta and 1,329-file Community inventories match the [architecture review](core-extraction.md#architecture-review-23-december-2026) and [release preflight](release-readiness.md#scope-and-preflight-23-december-2026), including all 32 Meta and nine Community decisions, status qualifications, duplicate numbers, amendments and governing references. No selective activation, helper validation or policy exception.

- [Meta](https://github.com/anarchitects/anarchitecture-meta/tree/30854c1f69b54e57d68073b51ca44e403e9fceac/adr) 0001–0004, 0023 placement amendment, 0027 and 0029 Boundaries and compatibility require an opaque host boundary, independent language-neutral evidence, retained fallbacks, plugin adoption and rollback checks. The four proposals on enrichment, hierarchy, Archi and layering grant no semantic changes. The framework, platform, application, modeling and service decisions do not expand supported lanes.
- 0013–0019, 0021, 0024 and 0028 preserve release authority, project tracking, cache correctness, frozen versions, public dependencies and reversibility. [Community](https://github.com/anarchitects/anarchitecture-community/tree/9285dc5d9a8e96aa9554b7a58e82225b6163e37b/docs/adr) 0001–0004 and 0007, the boundary guide and [transition record](https://github.com/anarchitects/anarchitecture-community/blob/9285dc5d9a8e96aa9554b7a58e82225b6163e37b/docs/governance/core-consumer-transition.md) keep adapters, extensions and hosts outside Core. SSR, EditorJS and Angular decisions cover separate products.
- Under the SDLC delegated autonomy rules and [registration](https://github.com/anarchitects/anarchitecture-meta/issues/96#issuecomment-7904810131), local verification can proceed. Johan accepts parity separately. Recheck source, scope, authority and the [reset rule](community-baseline.md#history-and-reset-procedure) on changes.

## Reproduce

Use the [local toolchain and Apple SDK](../README.md#qualify-local-packages). Set `COMMUNITY_REPO` to a complete local Git checkout of [Community](https://github.com/anarchitects/anarchitecture-community/tree/9285dc5d9a8e96aa9554b7a58e82225b6163e37b) or use the default sibling path. Fetch the locked Cargo dependencies and preload Yarn dependencies for both repositories. The runner uses a committed snapshot and Yarn's offline immutable install. The original checkout stays untouched. Install Docker with Linux AMD64 support and uv. Provision the Linux runtime locally from the Governance root.

```sh
export NX_NO_CLOUD=true
uv python install cpython-3.12.16-linux-x86_64-gnu --install-dir tmp/core-parity/python --no-bin
docker pull --platform=linux/amd64 node@sha256:115c0283a4266dd3efe6c0cd3841738842d8fd66fb8b4fd2eebbaee2ff7d27b8
yarn nx run workspace-checks:test-invalidation
yarn nx run workspace-checks:qualify-parity --output-style=stream
```

These manual targets are uncached. The first uses a disposable clone of Governance HEAD and a fresh local Nx cache. It never writes to the original source or commits a change. The second runs the working tree. It reads Community main before and after the checks, verifies the [baseline](community-baseline.json) and registry evidence, runs the [extraction suite](core-extraction.md#build-and-verification) with cache bypassed, and builds and packs all six consumers. It needs public access to GitHub, npm, Sigstore, crates.io and the locked PyYAML source on files.pythonhosted.org. No release credential is required.

The [fixture preparation](../tools/parity/prepare.py) checks historical objects, exact package versions, installed Core resolution and file contents. [Dependency preparation](../tools/parity/locks.mjs) pins the direct consumer versions and resolves public transitive packages into temporary npm locks. A pair must have identical lock entries outside the Core selection. Both platforms receive the same archives and locks. Each configuration runs `npm ci --offline --ignore-scripts` with only Node on PATH, followed by new processes for type and runtime checks. The Linux container runs as the Node user without network or host mounts. It receives the fixtures, archive inputs, package cache and Linux Python through stdin. No permanent application dependency or lockfile changes.

A source or registry discrepancy invalidates this result. Follow the [reset procedure](community-baseline.md#history-and-reset-procedure) before acceptance. For independent Rust verification, run `cargo test --frozen` and `python3 tools/governance-cargo/qualify-crate.py` after packaging with Rust and system tools on PATH and Node absent.

## Evidence

### Inputs and scope

- Governance `56f261f2a2ff27f6d3b7c09b13ef1d84b15cebd5` plus this verification change. No edits to runtime code, package manifests or versions. Community source `9285dc5d9a8e96aa9554b7a58e82225b6163e37b`, tree `3c74f81fa99f6787c37e21d297f62a87724773c1`. Its Rust source, Rust tests, binding source and v1 corpus trees match the destination. All 17 original tag objects and mapped Core trees matched. The [release replay](release-readiness.md#release-history-and-independent-versions) reproduced 0.4.5 and its notes.
- All three downloads matched the [recorded digests](community-baseline.json). Both npm provenance bundles verified. npm served 0.4.4 on `latest` and 0.4.5 on `next`. crates.io served unyanked 0.0.1. No version selection or upload.
- macOS 27.2.1 ARM64 with Rust/Cargo 1.100.1, Python 3.15.3, Yarn 4.19.0, Nx 24.1.1 and released `@anarchitects/nx-rust@0.0.3`. Linux x64 ran in Docker Desktop on the same host, using Linux AMD64 Node 24.24.0 bookworm-slim image ID `171871cd5a058e209fa2aa446dd48b41e2eeb0f86e81b9f5b2b1d22c65192670` and CPython 3.12.16. Both used Node 24.24.0, npm 11.21.3, TypeScript 6.0.3 and PyYAML 6.0.3. Community used its own Yarn 4.18.1 and Nx 24.0.6. Its workspace predates the plugin peer range. Only Governance exercises the plugin.

### Source, graph and artifacts

| Check              | Observed result                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| ------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Governance         | Seven workspace tests, all 23 Core tasks, 164 Vitest tests in 24 files, typechecks and formatting passed. Oxlint reported 13 existing warnings and zero errors. The isolated negative control added an undeclared `@nx/devkit` re-export. Both dependency inference and the source boundary rejected it. Five removed public types must fail to import.                                                                                                                                                 |
| Shared corpus      | 43 cases per implementation, including nine workspace cases, 29 evaluation cases and five host cases. The [reference](governance/core-0.4.4-reference.md) covers normalization and relations, profiles and policies, findings and diagnostics, measurements and health, envelopes, snapshots, handoff data, serialization and errors. The [replay](../packages/governance/core/tests/conformance/replay.ts) checks ordered values, expected errors and applicable UTF-8 bytes.                          |
| Rust               | Five integration tests and one doctest passed through the inferred task, explicit runner and standalone Cargo. No independent binding unit tests are claimed. Both crates ran inferred frozen check, release compilation, test, Clippy and rustfmt. Explicit build tasks stage the rlib and Node-API addon. The unpacked crate README application printed `2 findings` without Node.                                                                                                                    |
| Affected and cache | Nine changes tested for affected selection. A disposable Rust edit changed the missing node kind to `parity-probe`. The rlib, addon, portable pack and installed native call changed. JS and declarations stayed identical and disabled addons returned `unknown`. After removing outputs in the clone, an injected compile failure blocked the addon and pack. Restoring source gave three local producer hits and five matching digests after a fresh pack. No distributed or cross-host cache claim. |
| npm                | All 93 paths matched 0.4.5. All six JS/MJS files and 41 declarations matched byte for byte. Seven differences comprised the private manifest and updated repository metadata, README, expanded NOTICE, rebuilt addon and three declaration-map offsets. Core exports, dependencies, license and fallback conditions stayed intact. The packed addon matched the staged binary.                                                                                                                          |
| Cargo              | All 17 paths matched 0.0.1. All 13 source, license, attribution and lock files matched byte for byte. README, VCS metadata and two manifests differ. Parsed manifests agree apart from repository and private publication settings.                                                                                                                                                                                                                                                                     |

The resolved order is `governance-core-rust:cargo-build` → `governance-core-napi:cargo-build` → `governance-core:pack-portable-candidate` → `governance-core:test-portable-candidate`. The pack also needs the JS build. No cross-repository Nx edge is inferred. The consumer runner explicitly consumes the resulting tarball. The actual plugin and task checks are in [workspace tests](../tools/workspace/workspace.test.ts), [qualification](../tools/workspace/qualify.mjs) and the [invalidation probe](../tools/parity/invalidation.py).

A separate uncached run of Community's `@anarchitecture-community/source:validate-governance-release-gate` on the disposable source snapshot passed all 28 JS build, typecheck, lint and test tasks. The 705 tests covered Core 164, CLI 191, TypeScript adapter 133 and extension 15, dbt adapter 67, extension 102 and runtime 33. Python build, lint, 133 tests, CLI smoke and end-to-end rerun and the family artifact and boundary validator passed. The Python rerun overlaps the suite. Initial staging lacked access to uv-build. Running preparation with public PyPI access resolved it. Community's immutable install reported existing peer warnings.

### Installed comparison and rollback

The [consumer matrix](../tools/parity/matrix.mjs) exercises the installed packages in fresh processes. Every row uses the six consumers in the [pinned version table](community-baseline.md#consumers-retained-in-community). The current source set requires `^0.4.5`. For the earlier set the runner uses the actual published packages with compatible ranges. No Community dependency is overridden. Exact versions are checked at each resolution point. The separate Plugins fixture overrides only the Core 0.4.1 pins in `nx-governance@0.13.0`, `governance-adapter-nx@0.3.0` and `governance-extension-nx@0.2.0`. It runs the installed repo-health executor with Nx and devkit 24.0.6.

| Companions         | Core input              | macOS ARM64 | Linux x64 | Python host → runtime |
| ------------------ | ----------------------- | ----------- | --------- | --------------------- |
| Built Community    | published 0.4.5         | Native      | JS        | 0.0.11 → 0.1.9        |
| Built Community    | private candidate 0.4.5 | Native      | JS        | 0.0.11 → 0.1.9        |
| Published          | published 0.4.5         | Native      | JS        | 0.0.10 → 0.1.8        |
| Published          | private candidate 0.4.5 | Native      | JS        | 0.0.10 → 0.1.8        |
| Published rollback | published 0.4.4         | JS          | JS        | 0.0.10 → 0.1.8        |

Each installation checked 120 values and 210 types, strict NodeNext imports, ESM and CommonJS access, all 43 cases and [callback contracts](../packages/governance/core/tests/conformance/callbacks.mjs). The [probes](../tools/parity/consumers.mjs) cover opaque identity, registration and execution order, exceptions and rejections, cycles, getters, custom serialization, proxies and BigInt. The macOS trace verifies real installed native operations for the portable root, each CLI assessment, runtime, Python handoff and Nx. Disabled addons and both recognized load failures selected JS. Unexpected loader errors propagated. With the binary removed, macOS reported `MODULE_NOT_FOUND` and Linux continued on JS. Simulated Darwin x64 and Node 22 selectors are regression probes only.

| Fixture                                      | Nodes | Relations | Diagnostics | Violations | Measurements | Health |
| -------------------------------------------- | ----: | --------: | ----------: | ---------: | -----------: | -----: |
| TypeScript CLI, `@fixture/root`              |     4 |         5 |           8 |          4 |           13 |     26 |
| dbt CLI, `dbt:valid_project`                 |     9 |         5 |          13 |          8 |           17 |     59 |
| dbt runtime and Python handoff, same project |     9 |         5 |          13 |          2 |           17 |     59 |

The dbt CLI's expected assessment exit is 1. Its explicit profile differs from the runtime default. The Python check uses the [host handoff](../tools/parity/host.py) over JSON to the installed executable, with the original 0.0.10 host from `e73a7b4` for the older runtime. Both host manifests use contract 1.0.0. The Nx fixture found `candidate-consumer` and reported health 67.

The ten comparisons check ordered node IDs, relation identities and endpoints, diagnostic codes, severities and messages, finding identities, rule IDs and severity, measurement IDs, scores and contributing plugins, health and Nx health. The candidate must preserve the baseline's JSON key order for those fields within each platform. The original 0.4.5 macOS and Linux health objects already order keys differently. Sorting object keys alone, retaining array order, gives the same SHA-256 across the matrix, `ad46447213aaf3b9c15ed16b3e81747283e1cc76deda24c98add8ec969d3e8b2`. This comparison excludes volatile process metadata. The corpus separately checks exact bytes where required.

For workspace rollback, a separate disposable snapshot restored `.yarnrc.yml`, `package.json` and `yarn.lock` together from pre-#840 `20f4ca4f59bde2e2219a3a08dbca3bd9328e1523`. An offline immutable install with build scripts skipped restored workspace 0.4.5 for all six consumers. Restoring those files from `9285dc5` and reinstalling returned all six to npm 0.4.5. Application rollback used the 0.4.4 companion lock and reran the assessments above.

### Private inputs and acceptance boundary

| SHA-256                                                            | Input                                                                  |
| ------------------------------------------------------------------ | ---------------------------------------------------------------------- |
| `c3910733e889ee49875c16046f0ed8140319a1e322fc1dcc497d794733229a87` | Portable npm candidate                                                 |
| `c517b11b8bcd19fc78ac2abbf76eb112c073f1a833e2b71f55938b718446ff09` | Installed addon                                                        |
| `1670ff9966f4dd2d8df3f701bfcf5e937ab85567e2f180e8332aedab38886bea` | Private crate from the #14 merge base. Cargo records the Git revision. |

These results cover the local qualification lanes above. Linux used an x64 userspace under Docker Desktop emulation. There was no Linux native build, hosted CI run, external application deployment, Plugins adoption, dbt warehouse run or direct Python, WASM or JVM binding. Johan's bounded parity acceptance is separate from [release readiness](release-readiness.md) and [#8 cutover](https://github.com/anarchitects/anarchitecture-governance/issues/8). Community remains canonical.

## Toolchain requalification for #6

The [development dependency update](release-readiness.md#development-dependencies-and-disclosure-after-19) was tested locally on the #19 base, `22692c1`, on 23 December 2026. The candidate `yarn.lock` SHA-256 was `f46f1a1496d4f87d48845ff3fa786882e61e002a013bfb0f3c46375d1cd9c7b9`. The original evidence and Johan's acceptance above refer to the earlier toolchain. Community remained at `9285dc5` before and after the new run.

**Bundle comparison.** Vite 8.1.7 and Rolldown 1.1.8 changed the portable archive SHA-256 to `18419157fba3e3ed40059d2f903d2b728a59db08b23193f3176b2dbca175c4c5` in two uncached builds. Compared with the preceding private archive, 90 of 93 files matched exactly, including all 41 declarations, the native addon, host modules and notices. No Core source or package manifest changed.

- The shared assessment chunk changed from `assessment-artifacts-DBvOfvGe.js` to `assessment-artifacts-f0qG7Ri6.js`. Its three boolean expressions now use short-circuit evaluation in place of conditional expressions.
- Both entry points reference the renamed chunk. The shared chunk and index gained six pure annotations in total.
- The [archive checker](../tools/parity/prepare.py) still verifies the original registry bytes. It requires the exact new filename and SHA-256 of each of the three rebuilt outputs. The other comparisons remain in force. Local negative controls rejected a one-byte change to each of the 47 JavaScript and declaration files, a renamed or extra file, lost attribution and a stale addon.

**Installed results.** All five configurations in the matrix above passed on macOS ARM64 and emulated Linux x64, including rollback to 0.4.4. Both produced the same result digest as the original run, `ad46447213aaf3b9c15ed16b3e81747283e1cc76deda24c98add8ec969d3e8b2`. The checks covered 330 exports, 43 cases, the six Community consumers, Python handoff and Plugins probe. Both npm attestations, all three registry downloads, mapped tag history and the historical npm changelog were rechecked. The private semantic crate passed all 17 file comparisons under the existing rules.

A disposable checkout with the proposed manifest and lock passed the independent version probes and cache invalidation test. Neither package advanced. The Rust probe changed the installed native result, a failed compilation blocked packaging, and restoring the input recovered all five expected digests.
