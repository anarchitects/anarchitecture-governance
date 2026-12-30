# Governance Core parity

## Node interoperability

The portable npm package selects one Rust binding before the first call.
The qualified macOS ARM64 configuration uses Node-API. Other Node hosts
and disabled or unloadable addons use the same Rust operations compiled to
WebAssembly. Nx builds the latter with `governance-core-napi:wasm-prepare`.
The [shared tests](../packages/governance/core/tests/conformance) check
the original root API, six architecture operations and both binding paths.
Historical results below describe the versions tested at the time.

JavaScript still runs extension callbacks, registered rule objects and the
exception applicator. It returns caller-owned records after Rust selects them.
Opaque metadata can stay in JavaScript during normalization, signal merging
and report filtering. For example, a cycle inside node metadata does not
prevent Rust from choosing the last node with a given ID.

The legacy API still needs JavaScript when evaluating a value would involve
observable getters, proxies, object-valued keys, custom coercions or information
that cannot cross the data boundary intact. Resolvers without the Node export
condition retain the existing default entry. Architecture inputs have no such
legacy contract. They require portable data and never replay a failed call.
See the [current package instructions](../packages/governance/core/README.md)
and [caller inventory](#javascript-callers-after-cutover).

### Nx Rust 0.0.7 integration

[The workspace](../nx.json) retains isolated discovery and both bindings on the
same private crate. The [published plugin](https://www.npmjs.com/package/@anarchitects/nx-rust/v/0.0.7)
supplies both `cargo-build` targets. Core uses `stageBuilds.release` for
`rust/dist/native/libanarchitects_governance_core.rlib`. The binding uses
`nodeApi.native` for `bindings/napi/dist/native/governance-core.node`.
Both use the release profile with default features disabled. The semantic
build precedes the addon and the separate `wasm-build`. The portable pack
waits for `node-prepare`, `wasm-prepare` and the JS build.

**Cache boundary.** [Plugins #804](https://github.com/anarchitects/anarchitecture-plugins/pull/804)
qualifies local-only Cargo artifacts and Node-API staging copies on macOS
ARM64, Linux x64 glibc and Windows x64 MSVC. Core compiles dependencies from
crates.io. Its two reviewed compile steps can restore only on macOS ARM64.
Governance keeps WASM generation fresh on every host.

The [registration](../tools/governance-cargo/nx-rust.cjs) leaves cache
eligibility to the plugin. It supplies the existing registry reviews only
for their approved host with `NX_NO_CLOUD=true`, `NX_DISABLE_REMOTE_CACHE=true`
and `NX_DAEMON=false`. Each fresh `cargo-build-check` fingerprints live inputs.
Only `cargo-build-compile` can restore compiled files. The public target
revalidates inputs and digests before staging. Leave `native-inputs` and
`native-compiled` to the plugin. Use `--skipNxCache` for a cold reviewed run.

Direct registration would require those environment settings even for
ordinary builds. It would also apply the same digest on every host. The
plugin checks that digest against Cargo's platform-filtered selection even
when restoration is disabled. With the same frozen lockfile and options,
the library and addon resolve 64 and 88 registry packages on macOS ARM64,
62 and 87 on Linux x64 glibc and 62 and 86 on Windows x64 MSVC. For example,
only the macOS selections include `core-foundation-sys`. An unmatched host
uses ordinary fresh staging. A mismatch within a reviewed build fails closed.

For ordinary execution with caller flags, keep `NX_NO_CLOUD=true` and unset
`NX_DISABLE_REMOTE_CACHE` before starting Nx. The adapter preserves the plugin's
manifest ownership check and selects the fresh macOS addon configuration.
The [WASM task](../packages/governance/core/bindings/napi/.env.wasm-build) and
[fresh macOS addon](../packages/governance/core/bindings/napi/.env.cargo-build.fresh)
remap Cargo home independently. Reviewed builds remap their private Cargo home
internally. The packer normalizes the addon mode to 0644 on both paths.

The [native CI matrix](agov-compatibility.md#ci-coverage-for-core-and-agov)
checks the actual staged outputs and exercises the addon, JS and WASM across
Node LTS versions. The [upstream packed checks](https://github.com/anarchitects/anarchitecture-plugins/actions/runs/52629842683)
cover the plugin fixtures independently. Neither expands the shipped native
support policy.

### Nx Rust 0.0.6 integration

Both inferred producers and the following registry reviews were introduced
in [#123](https://github.com/anarchitects/anarchitecture-governance/pull/123).
The same reviews apply to the unchanged macOS selections in 0.0.7.

Adding the [Bitol workspace member](../packages/governance/bitol/README.md)
changed both review digests because nx-rust includes the root Cargo manifest.
On 30 December 2026 both frozen macOS ARM64 dependency graphs matched the
0.0.7 review, including features, build scripts and procedural macros. The
registry archives matched the lockfile checksums. Neither producer depends
on the integration.

**Registry review, 29 December 2026.** The frozen macOS ARM64 selections
contained 64 registry packages for the library and 88 for the addon.
We checked the archives against `Cargo.lock` and reviewed the selected features
and executable dependencies against the plugin's isolated environment.

- The library's 13 registry build scripts use compiler and target probes,
  packaged ICU data and generated files under Cargo's output directory.
  The five macros derive code from Rust inputs (displaydoc, Serde, Yoke,
  ZeroFrom and ZeroVec).
- The addon adds the napi and napi-sys target checks and the futures and
  napi derive macros. The [local build script](../packages/governance/core/bindings/napi/build.rs)
  selects napi-build's dynamic lookup on macOS. The isolated compiler receives
  neither ICU data overrides nor NAPI declaration output settings. The external
  conformance corpus remains an input to `test-native-crate`.

A changed selection fails closed. To review a change, set the relevant
`localCache.reviewedRegistry` to `inspect` and run the project's
`cargo-build-check` in the local environment above, library first. Review
the reported selection and build-time reads before accepting a new digest.
Repeat [qualification](../README.md#qualify-local-packages) and
`workspace-checks:test-invalidation` on the candidate revision. To roll back
both producers, use a clean checkout of [the 0.0.5 integration](https://github.com/anarchitects/anarchitecture-governance/commit/a9a25ca2a8f31354376fad0785a565e92789cbbf)
with its lockfile and an immutable install.

**Verification.** [Plugins #800](https://github.com/anarchitects/anarchitecture-plugins/pull/800)
demonstrated clean restoration on this graph with Rust/Cargo 1.100.1, Nx
24.2.1 and Yarn 4.19.0. Local checks used that tuple, Node 24.24.0 and
wasm-bindgen 0.2.130. The npm plugin archive SHA-256 was
`831bfd82e66fc4e299821db9e21e4555e268e16f14ef5a3505b0ff682081a559`.
Project names and local edges matched 0.0.5. The original Vitest placeholder
worked. The [invalidation probe](../tools/parity/invalidation.py) rejected a
changed build script, propagated a Rust edit to both installed bindings and
blocked packing after a compile error. After cleaning outputs and restoring
source, both compile steps and the JS build hit local cache. Fresh WASM and
packing reproduced all six digests.

The fresh and reviewed portable archives matched the clean 0.0.5 rollback
(SHA-256 `59a67536e14fd4d96c0524ec002308bfae4593fecf38b36b7712153712b97c69`).
The installed addon retained `@rpath/governance-core.node`. Checks covered
330 exports, 22 traced operations, 43 cases on each binding, callbacks,
JavaScript fallback and rejected addons. An offline Linux x64 Node 24.24.0
consumer passed all 43 cases with and without addons. Cache qualification
remains local to macOS ARM64.

### Nx Rust 0.0.5 integration

This historical record describes [the 0.0.5 checkout](https://github.com/anarchitects/anarchitecture-governance/tree/a9a25ca2a8f31354376fad0785a565e92789cbbf).
[The workspace](https://github.com/anarchitects/anarchitecture-governance/blob/a9a25ca2a8f31354376fad0785a565e92789cbbf/nx.json) registers `nodeApi` and `wasm` on the same private
cdylib. Both point to the Core Rust crate for semantics and to the existing npm
package for distribution. The plugin now infers the npm-to-binding dependency.
The npm packer still owns the synchronous loader, declarations and export conditions.

- `node-prepare` waits for the [explicit addon build](https://github.com/anarchitects/anarchitecture-governance/blob/a9a25ca2a8f31354376fad0785a565e92789cbbf/packages/governance/core/bindings/napi/project.json),
  which depends on the Core rlib. Both [producers](https://github.com/anarchitects/anarchitecture-governance/blob/a9a25ca2a8f31354376fad0785a565e92789cbbf/tools/governance-cargo/run.py)
  fingerprint the toolchain and Apple SDK and restore staged outputs from local
  cache. The addon stays at `bindings/napi/dist/native/governance-core.node`.
- `wasm-prepare` waits for `wasm-build` and its Core release prerequisite.
  The uncached web build writes to `dist/governance-core-wasm`. Portable packing
  waits for both preparation tasks and the JavaScript build.
- [Plugins #792](https://github.com/anarchitects/anarchitecture-plugins/issues/792)
  lets `isolateDiscovery` ignore caller flags and wrappers during Cargo discovery.
  Fresh graphs succeeded with invalid `RUSTFLAGS`, `CARGO_ENCODED_RUSTFLAGS`,
  `RUSTC_WRAPPER` or `RUSTC_WORKSPACE_WRAPPER`. Actual Cargo checks rejected
  invalid flags and a missing wrapper. Keep the WASM target flags that remap
  Cargo home to `/cargo-work/cargo-home` and the caller’s toolchain checks.

**Local verification, 29 December 2026.** On macOS ARM64, Node 24.24.0, Nx 24.2.1,
Rust/Cargo 1.100.1 and wasm-bindgen 0.2.130, the [published plugin](https://github.com/anarchitects/anarchitecture-plugins/releases/tag/nx-rust%400.0.5)
matched archive SHA-256 `3719dc2ea0ea44aed79e108f75e94faaa85f5c1b8ad4e2840ec8c299960c96d4`.
The [paired graph regression](rolling-validated-baseline.md#compare-one-changed-toolchain)
confirmed [Plugins #791](https://github.com/anarchitects/anarchitecture-plugins/issues/791).
The project set and local edges matched 0.0.4. A separate 0.0.4 checkout passed
immutable installation and workspace tests.

For [Plugins #790](https://github.com/anarchitects/anarchitecture-plugins/issues/790),
a disposable checkout used inferred `node-build` with the release profile,
no default features and the same addon path. The trial also used the concrete
Vitest output `{workspaceRoot}/coverage/packages/governance/core` from the
upstream reproduction. With the original `{options.coverage.reportsDirectory}`
placeholder, the plugin reported an overlap with the addon directory during
graph discovery. [Plugins #796](https://github.com/anarchitects/anarchitecture-plugins/issues/796)
tracks this false positive. The retained producer needs no coverage change.

Each producer ran twice without Nx cache, once independently and once
alongside WASM. All four outputs had install name `@rpath/governance-core.node`. Each pair matched byte
for byte. The two producers yielded different binaries.

| Producer | Addon SHA-256                                                      |
| -------- | ------------------------------------------------------------------ |
| Explicit | `da4e834044fdee6c1d2e4f90d1320419f10469c6f1f7a5490848ee052cf919ff` |
| Inferred | `32dc700d23eb205d5ba93243d4da3697316f4e9e1b1113cdbbbdbe7123fb157c` |

Both installed tarballs preserved their staged addon bytes and passed 330 exports,
43 cases on each binding, 22 traced native operations and loader failure checks.
Both modules returned `core` from `builtInRulePackId()`. Independent and parallel
builds preserved all four WASM files. In the inferred trial, invalid Rust flags
and a missing wasm-bindgen each failed the intended task, removed its stale
output and left the other binding intact.

[Plugins #741](https://github.com/anarchitects/anarchitecture-plugins/issues/741)
remains the reason to retain explicit compilation. The plugin can cache a local
copy after recompilation. Its build cache does not cover this dependency graph
and build script. The [invalidation probe](../tools/parity/invalidation.py)
propagated a Rust edit to both installed paths, blocked packing on compilation
failure and restored the rlib, addon and JavaScript from three local cache hits.
Fresh WASM and packaging reproduced all six baseline hashes.

## Historical qualification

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

## JavaScript callers after cutover

**The architectural objective is zero duplicated governance semantics, while retaining the JavaScript interoperability layer.** Rust Core owns the rules and calculations. The JavaScript host preserves the npm API, invokes callbacks and maintains observable object identity, property access and error behavior.

The [installed comparison and fallback decisions](#installed-comparison-and-fallback-decisions) cover the combined changes from #85 and #86. Remove a JavaScript calculation only when every supported caller has a verified replacement or an accepted migration with tested rollback.

**27 December 2026 · [#84](https://github.com/anarchitects/anarchitecture-governance/issues/84) under [#36](https://github.com/anarchitects/anarchitecture-governance/issues/36).** The inventory below describes npm 0.4.5. Its JavaScript CLI asks for both a graph and a workspace from the same adapter result. Only the workspace can reach Rust in that version. See [the source candidate](#graph-and-policy-routing-in-the-source-candidate) for the changes under [#85](https://github.com/anarchitects/anarchitecture-governance/issues/85).

### What selects JavaScript

The [portable packer](../tools/governance-cargo/pack-npm-candidate.mjs) changes the root export map. Reading the workspace manifest or importing `dist/index.js` alone misses that change. In the retained npm 0.4.5 archive, types resolve to `dist/index.d.ts`. Node selects an implementation at import time, then the native host checks each operation separately.

| Upon import                                            | Result                                                                                                                                                                                                                                                                                                                                       |
| ------------------------------------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Default export condition, including `node --no-addons` | `dist/index.js` directly. No binary lookup. The 0.4.4 rollback is also JS only.                                                                                                                                                                                                                                                              |
| `node-addons` condition                                | [Portable entry](../tools/governance-cargo/portable-entry.mjs) starts with JS. Only Darwin arm64, exactly Node 24.24.0, Node-API ≥10 and synchronous ESM loading (`process.features.require_module`) together attempt [the host](../packages/governance/core/host/index.mjs). Linux, Windows, Intel Macs and other Node versions stay on JS. |
| Qualified host, disabled or unloadable binary          | `ERR_DLOPEN_DISABLED` and `ERR_DLOPEN_FAILED` select JS for the module before any call.                                                                                                                                                                                                                                                      |
| Qualified host, missing binary                         | `MODULE_NOT_FOUND` propagates. Unexpected load errors propagate too. On Linux the missing binary is never requested.                                                                                                                                                                                                                         |

The [compatibility matrix](agov-compatibility.md#ci-coverage-for-core-and-agov) builds Rust and a **test-only** binding on Linux, macOS and Windows, x64 and arm64, and exercises Node LTS hosts. That matrix does not expand the npm selector. Preserve the [accepted installed comparisons](#installed-comparison-and-rollback), including Linux x64 and the simulated selector cases.

After loading, [the host](../packages/governance/core/host/assessment.mjs) checks each stage's actual data before serialization. It accepts well-formed strings, booleans, null, finite numbers except negative zero, dense arrays and plain data objects, including null prototypes. Undefined, BigInt, functions, symbols, nonfinite numbers, ill-formed strings, array holes, extra array properties, non-enumerable data, custom prototypes, proxies, accessors, custom serializers and cycles can require JS. Descriptor checks avoid invoking getters or serialization hooks. Repeated references outside the ancestor chain are allowed. A rejected input affects that stage. An error after dispatch propagates without replay. The generic stage wrapper maps `InvalidArg` to `TypeError`, and the binding preserves syntax errors.

### Which implementation runs in 0.4.5

The packed host overrides **10 of 120 runtime exports**. Everything else remains a re-export of the TypeScript build. The [Node-API binding](../packages/governance/core/bindings/napi/src/lib.rs) exposes seven assessment operations plus a rule-pack ID helper. The latter is not an eighth assessment stage. [`runAssessment`](../packages/governance/core/src/core/evaluation/assessment-artifacts.ts) drives both paths in JS. Internal TypeScript calls keep their own imports even when a root export is overridden.

| Caller or stage                                                                                                                             | Eligible native route and remaining JS work                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| ------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `buildGovernanceWorkspace`, aliases `buildGovernanceInventory`, `buildGovernanceWorkspaceFromAdapterResult`, `normalizeGovernanceWorkspace` | [Adapter](../packages/governance/core/src/core/adapter/adapter.ts) → [graph normalizer](../packages/governance/core/src/core/graph/internal-normalization.ts) in JS. Native `assessmentWorkspace` → `assessment::assessment_workspace` → `normalize_workspace` for portable flat or nested arrays with string node IDs, string relation endpoints and absent, null or string relation IDs. JS preserves malformed input errors, coercions and object-key identity. Native handles restore references to carried fields such as metadata, evidence, tags and diagnostics. [`normalizeGovernanceGraph`](../packages/governance/core/src/core/graph/graph-normalization.ts) is a separate JS export. |
| `buildGovernanceAssessmentArtifacts` → workspace resolution                                                                                 | The runner returns a supplied workspace by reference, preferring it over adapter data, or raises the existing missing-input error. Only adapter input needs normalization. Enrichers run before policy.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| `evaluateGovernancePolicies` and `evaluateBuiltInGovernancePolicies`                                                                        | Both overloads use `evaluatePolicies` → `policy::evaluate_policies` with portable workspace and profile. Missing profile returns the [JS empty result](../packages/governance/core/src/core/evaluation/built-in-rules.ts). Direct profile normalization, `evaluateCoreBuiltInPolicyViolations`, exported rule objects and rule-pack execution remain JS.                                                                                                                                                                                                                                                                                                                                          |
| Runner policy and exceptions                                                                                                                | `assessPolicy` → `assessment::assess_policy` for portable workspace/profile with no exceptions or conformance findings. Either nonempty collection sends the whole stage through JS built-ins and [exception handling](../packages/governance/core/src/core/diagnostics/exception-runtime.ts), preserving dates and original exception and finding objects. Extension rules run afterwards.                                                                                                                                                                                                                                                                                                       |
| Runner core signals                                                                                                                         | `assessmentSignals` → `assessment::assessment_signals` for portable workspace, profile, application and optional graph snapshot. Active conformance findings force JS to keep nested metadata references. Direct graph, conformance, policy and combined [signal builders](../packages/governance/core/src/core/evaluation/signal-builders.ts) remain JS, including internal merges.                                                                                                                                                                                                                                                                                                              |
| `mergeGovernanceSignals` and runner merge                                                                                                   | After signal providers, `mergeAssessmentSignals` → `signals::merged_signal_indices` selects original signal objects by index. JS handles nonportable groups. Preserve first-winner identity and ordering.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| `calculateGovernanceMetrics`, alias `calculateMetrics`, and runner measurements                                                             | `assessmentMeasurements` → `metrics::calculate_metrics` for portable input. Otherwise [JS metrics](../packages/governance/core/src/core/evaluation/metrics.ts) sees the original values. Extension measurements follow core measurements.                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| Runner finalization                                                                                                                         | `finishAssessment` → `assessment::finish_assessment` computes recommendations, health, exception summary, breakdowns and optional top signals using profile, application, signals, measurements, violation rule IDs, warnings and top-signal option. JS handles nonportable projections and restores workspace, arrays and extension values. Direct `buildGovernanceAssessment`, top helpers, `calculateGovernanceHealth` / `calculateHealthScore` and `buildGovernanceRecommendations` / `buildRecommendations` remain JS.                                                                                                                                                                       |

Keep extension registration, context, callback invocation and async rejection in the host. A function inside a registry does not disqualify an unrelated portable stage. Preserve callback counts, provider order, original thrown values and returned references. The public snapshot, drift, delivery-impact and AI helpers also stay in JS. Rust [snapshot](../packages/governance/core/rust/src/snapshot.rs) and [handoff](../packages/governance/core/rust/src/handoff.rs) functions have no corresponding npm dispatch. Public imports and the corpus still exercise these surfaces.

### Which consumers reach those stages

Compared Governance at [#96](https://github.com/anarchitects/anarchitecture-governance/commit/c106fccacadc3af32540d15d045737c524fd5956) with [cutover](https://github.com/anarchitects/anarchitecture-governance/commit/9efdbf4). Core's TypeScript, portable selector, Node host and binding sources are unchanged. Rust extracted the graph snapshot helper and added composition. The npm binding still exposes the same operations. [Community #841](https://github.com/anarchitects/anarchitecture-community/issues/841) transferred tracking. The [six-consumer transition](https://github.com/anarchitects/anarchitecture-community/blob/9285dc5d9a8e96aa9554b7a58e82225b6163e37b/docs/governance/core-consumer-transition.md) remains the installed and rollback baseline.

- **npm CLI and in-process callers.** [`runAgovAssess`](../packages/governance/cli-js/src/check.ts) has identical source in the [0.6.1 release](https://github.com/anarchitects/anarchitecture-community/blob/bdee2baae606f224ed0e76c431dde118db73f866/packages/governance/cli/src/check.ts) and Governance 0.6.4. The standalone loader normalizes the profile in JS. Assess builds a separate graph, builds the workspace, registers extensions, passes that prebuilt workspace to the runner and can supply missing top signals. Check and assessment queries reuse that path. Manual loading already builds a workspace before returning adapter data. Inspect, dependencies and workspace validation call the workspace export directly.
- **TypeScript and dbt integrations.** The [Community adapters](https://github.com/anarchitects/anarchitecture-community/tree/7527b9bbb6e49d00c2febfa9669bfd4a6c210838/packages/governance) supply records. Their extensions use expansion helpers and contribute through JS callbacks. These four packages do not each run a separate policy engine. The [Node dbt runtime](https://github.com/anarchitects/anarchitecture-community/blob/7527b9bbb6e49d00c2febfa9669bfd4a6c210838/packages/governance/runtime-dbt/src/runtime.ts) builds the workspace and invokes the runner. After collecting diagnostics and recommendations it calls `buildTopIssues`, health and assessment construction directly in JS. Keep these for runtime consumers including Python 0.0.10 → npm runtime 0.1.8 and the retained Community source → 0.1.9 path.
- **Nx.** [Plugins composition](https://github.com/anarchitects/anarchitecture-plugins/blob/5d650b432525de05e909c8bef2b696b6d59eaae0/packages/governance/src/plugin/compose-governance-runtime.ts) supplies a workspace, callbacks, optional exceptions, conformance findings and time. Its [reporting code](https://github.com/anarchitects/anarchitecture-plugins/blob/5d650b432525de05e909c8bef2b696b6d59eaae0/packages/governance/src/plugin/run-governance.ts) also uses direct assessment, drift and handoff helpers. The three packages still pin Core 0.4.1. Only the disposable parity probe overrode those pins. No downstream adoption is inferred.
- **Native paths.** [Rust agov](../packages/governance/cli/src/main.rs) handles manual assessment directly in Core. CLI 0.0.2 registered integrations and the standalone [Python 0.0.11 wheel](../packages/governance/host-dbt/src/lib.rs) use [Rust runtime stages](../packages/governance/runtime/src/lib.rs) and the separate executable adapter. The [environment preview](agov-compatibility.md#trace-a-core-migration-with-agov) also stays in Rust. None requires npm Core. Explicit JS integration dispatch through `AGOV_NODE_CLI` hands the entire invocation to Node once and retains the npm paths above.

### Focused checks and first migration

On macOS arm64, Node 24.24.0, Node-API 10, verified the retained 0.4.5 tarball against the [baseline digest](community-baseline.json) and compared all three host files with this checkout. Traced the built JS CLI with the [parity fixtures](../tools/parity/matrix.mjs) and [addon preload](../tools/governance-cargo/trace-candidate.cjs). The TypeScript CLI, dbt CLI and Node dbt runtime each reached workspace, policy, signals, merge, measurements and finish. Health was 26, 59 and 59 respectively. The preload records first use per operation. These traces establish dispatch on those inputs only.

A separate per-call trace of the extracted package counted two `assessmentWorkspace` calls for the manual CLI and one for an injected adapter. Direct graph normalization made zero native calls. Direct policy reached `evaluatePolicies` with a profile and skipped it without one. A prebuilt workspace skipped normalization. Adding an exception skipped native policy, an active conformance finding skipped native policy and core signals, and BigInt workspace metadata left only merge and finish native. With `--no-addons` all ten overrides disappeared and the same manual and injected examples retained health 67.

### Graph and policy routing in the source candidate

The [#85 candidate](https://github.com/anarchitects/anarchitecture-governance/pull/98) overrode 12 of 120 runtime exports with the same seven binding operations and platform selector. The [per-call checks](../packages/governance/core/tests/conformance/graph-policy.mjs) run in the native binding and portable candidate targets.

- `normalizeGovernanceGraph` now calls `assessmentWorkspace` once for eligible input. Only nodes and relations cross for this call. Graph and workspace records stay separate, with shared metadata. The workspace aliases and adapter stage use the same normalizer. A prebuilt workspace bypasses it.
- `evaluateCoreBuiltInPolicyViolations` now uses `evaluatePolicies`, as do both overloads of `evaluateGovernancePolicies` and its alias. With exceptions or findings the runner uses that same Rust evaluator, then applies exceptions in JS to keep original records and dates. The host restores the previously exposed field order and references to profile arrays. Ordinary assessments continue through `assessPolicy`.
- The JS fallback still serves unsupported hosts, missing profiles, malformed records and inputs with observable accessors, proxies or nonportable data. Graph-only fallback skips workspace headers. A getter on the assessment input keeps the runner in JS to preserve read order. JS still owns extension callbacks, individual rule objects and registered rule packs.

Compared the private pack with the [digest-verified 0.4.5 archive](community-baseline.json) on Node 24.24.0 with the macOS ARM64 addon enabled, disabled and rejected, and on Linux x64 without an addon. The 43 cases, [callbacks](../packages/governance/core/tests/conformance/callbacks.mjs) and focused checks passed. Duplicate winners kept their first slot, the generated ID stayed `canonical:b->a:unknown:1`, and endpoints, diagnostic order, errors and caller references matched. With the addon enabled, injected and manual CLI workspace calls rose from one and two to two and three respectively. Both kept health 67. The TypeScript CLI, dbt CLI and Node dbt runtime retained their graphs where present, workspaces, diagnostics, violations and health (26, 59, 59) in each macOS mode tested with those fixtures (enabled and disabled).

### Signals and reports in the source candidate

[#86](https://github.com/anarchitects/anarchitecture-governance/issues/86) brings the unreleased host to 28 of 120 runtime exports. The [Node binding](../packages/governance/core/bindings/napi/src/lib.rs) exposes nine more operations for direct callers of existing Rust calculations. The npm API and platform selector stay unchanged.

- Graph, conformance, policy and combined signal builders use the [Rust signal functions](../packages/governance/core/rust/src/signals.rs) used by the assessment runner. Node parses caller timestamps before Rust derives IDs. Direct builders keep repeated signals. The merge selects the first occurrence of each ID. Rust returns source indices through sorting and selection so [the host](../packages/governance/core/host/results.mjs) can restore nested values even for identical findings or skipped rules.
- Active findings can now use `assessmentSignals`. A supplied graph snapshot replaces the workspace for this stage. Both metric exports and the runner continue to use `assessmentMeasurements`. Extension providers see the original selected signals and add their measurements after Core.
- Direct assessment assembly keeps JS shallow copies and uses [Rust report selection, grouping and breakdowns](../packages/governance/core/rust/src/assessment.rs). Unfiltered arrays retain their identity. Filtered arrays contain the original records. Health and recommendation aliases use the [same calculations](../packages/governance/core/rust/src/metrics.rs) as report finalization. Direct health results retain the caller's dominant issues.

The [dispatch checks](../packages/governance/core/tests/conformance/signals-reports.mjs) compare direct calls with full assessments and cover all four report types, top-signal options, warnings, scores, duplicate IDs and reference identity. Run `NX_NO_CLOUD=true yarn nx run governance-core:test-portable-candidate` on the qualified host. The 43 cases and [callback checks](../packages/governance/core/tests/conformance/callbacks.mjs) also exercise registration order, extension measurements, thrown values and rejected promises.

On Node 24.24.0, the private pack matched the retained 0.4.5 archive on macOS ARM64 with the addon enabled, disabled and rejected, and on Linux x64 with JS. The qualified pack reached all 16 traced operations. The TypeScript CLI, dbt CLI and Node dbt runtime kept health scores of 26, 59 and 59 with addons enabled and disabled. The dbt runtime also reached Rust for grouping, health and both breakdowns. Fixture comparisons excluded live timestamps and their derived signal IDs. The fixed snapshots checked IDs directly.

### Installed comparison and fallback decisions

**27 December 2026 · [#87](https://github.com/anarchitects/anarchitecture-governance/issues/87).** All ten installations passed across the [#99 candidate](https://github.com/anarchitects/anarchitecture-governance/pull/99), published baseline and rollback. Every changed JavaScript stage still serves callers on Linux x64 and with `node --no-addons`, even when the same input reaches Rust on macOS ARM64. We retained each fallback. No consumer migration or intentional compatibility change is required.

The [selector](#what-selects-javascript) is unchanged. On the qualified Mac, the installed addon ran for the TypeScript and dbt CLI assessments, the dbt runtime, the legacy Python handoff and Nx. Disabled and unloadable addons selected JS. A missing binary and unexpected loader errors still surfaced. The host also needs these paths when the addon loads successfully.

- **Workspace and policy.** Keep JS normalization for observable getters, proxies and object keys whose identity matters. Keep missing-profile behavior, individual rule objects, registered rule packs and exception application in JS.
- **Signals and measurements.** Keep JS calculations for inputs that cannot cross the binding intact, such as executable metadata. Extension providers receive the original selected signals. A thrown value or rejection propagates once without retrying the callback.
- **Reports and health.** Keep JS evaluation for nonportable records. For eligible calls Rust selects records and computes results, while JS preserves caller references, unfiltered arrays and nested values.

#### Installed checks and rollback

Reused the [five configurations and comparison fields](#installed-comparison-and-rollback) on macOS ARM64 and in an emulated Linux x64 container with Node 24.24.0. The source set used Governance's JS CLI 0.6.4 and the five Community adapter, extension and runtime packages. The published set used CLI 0.6.1 and its compatible companions. Only the disposable Nx fixture overrode its Core pins.

Staged the retained archives and new private pack separately from the frozen #7 extraction check. The [lock builder](../tools/parity/locks.mjs) and [matrix](../tools/parity/matrix.mjs) ran unchanged. Each clean offline installation resolved one Core copy and passed 43 cases, the callback, identity and error checks, and imports of 120 runtime values and 210 types. The ordered comparisons matched within each platform and the cross-platform digest matched #7. Health stayed at 26 for TypeScript, 59 for all three dbt paths and 67 for Nx.

Restoring the 0.4.5 baseline manifest and lockfile on macOS kept the same consumers and reproduced the candidate results. The 0.4.4 rollback passed on both platforms with the older compatible set. The [npm example](../packages/governance/core/README.md#quick-start) printed `package:api` and `dependency` on macOS with and without addons for all three Core archives.

Separate Cargo consumers used the unpacked candidate and retained 0.0.1 archive. Both passed the shared workspace and evaluation tests and printed `2 findings` for the [Rust example](../packages/governance/core/rust/README.md). The candidate also passed composition and migration tests. These local checks leave package identities, channels and versions unchanged. Registry verification remains with [#25](https://github.com/anarchitects/anarchitecture-governance/issues/25) and [#37](https://github.com/anarchitects/anarchitecture-governance/issues/37).
