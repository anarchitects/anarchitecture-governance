# Governance Foundation workspace review

## Scope and preflight, 23 December 2026

Codex performed a fresh complete review for [#3](https://github.com/anarchitects/anarchitecture-governance/issues/3) using ADR-0027's transition procedure. Local workspace preparation and isolated verification are in scope. Community, Modeling and Plugins supply read-only references. No changes to their sources, runtime contracts, credentials, protected settings or releases are in scope.

The clean Git trees matched GitHub main at inspection. Governance `df137e395b243694161a93522b6399aa2981aadf` contains the Nx instructions and scaffold, including the cloud connection from #1, with no local ADRs. The [Meta tree](https://github.com/anarchitects/anarchitecture-meta/tree/30854c1f69b54e57d68073b51ca44e403e9fceac) contains 32 decisions under [adr](https://github.com/anarchitects/anarchitecture-meta/tree/30854c1f69b54e57d68073b51ca44e403e9fceac/adr) (tree `c05d82c75b6d2e841da64fabfa60198acadc7711`). Full tracked tree enumeration and document references identified no additional ADR directories. The revision and paths identify the source blobs including separate 0001 and 0008 records. The installed preflight bundle matched Meta tree `a5e8e4bdc9fe7171627aa6427eac12701407490c`. No selective review, prior readiness, signed helper evidence or exception was used.

### Findings and applicability

All decisions below are accepted except the four proposals identified explicitly. Section names refer to the pinned Meta sources.

- ADR-0001.md (landscape), 0001 two implementation styles, 0002 and 0004 Decisions keep independent repository responsibilities, both Bricks styles and local implementation ownership. No new application, service or third Bricks style. 0003 and 0027 Composition and Transition retain the local Nx instructions and full preflight. Modern Angular 0008 A12 also preserves this requirement.
- Proposed 0001 cooperative enrichment and 0005–0007 governance inheritance, Archi and layering grant no semantic scope. No new policy, extraction adapter, reference format or host.
- Both 0008 framework decisions, 0009–0012 and 0022 cover Angular, Nest, authentication, public HTTP and their support windows. No such implementation or transport contract changes. The framework lifecycle does not establish a Node or Nx support window.
- 0013 Decision and Zero-major versions, 0017 accepted amendment and 0028 Minimum guarantees preserve independent history and Nx-derived versions. Validate scopes and keep publication disabled. 0024 sections 1–5 apply to later distributed package documentation and installed examples. This workspace has no new public entry point.
- 0014 Security, Renovate and accepted RVB amendment separate security from routine maintenance, require human merge and bind evidence to exact inputs. No standing verification or hosted service activation. 0015 Caching, Affected selection and Attribution require explicit safe outputs, conservative verification on unknown comparisons and matching checkout identity. See also Meta docs/ci/nx-cloud-commit-attribution.md.
- 0016 Architecture authority, 0019 Decision, docs/ownership.md (Governance Foundation), docs/sdlc.md (delegated autonomy), docs/execution-resource-lifecycle.md and #2 assign Johan technical and capability acceptance, PWG ecosystem authority. Local checks and scratch only, ample host capacity at inspection (99 GiB free). Preserve shared caches and unique evidence. Project acceptance, hosted execution and disclosure remain separate.
- 0018 and 0021 upstream/cutover rules exclude shared private packages or forced adoption. 0020 infrastructure and 0026 application paths do not apply to a library workspace. 0025 keeps products, Workbench and Modeling separate.
- 0023 Governance Core placement amendment and 0029 Workspace and release choices, with AP-18–20 and the catalog, ecosystem model and interactions, permit private qualification with Cargo independent of Node. Community stays canonical until accepted cutover. Retain the JS fallback, explicit producers, callbacks and rollback. The dated plugin availability observation in 0029 is superseded by the tagged distribution specified in #3.

### Entry decision

Ready for local preparation under the owner's #3 direction, including Nx Oxlint and Oxfmt. No blocking conflict found. Reference revisions are Community `9285dc5d9a8e96aa9554b7a58e82225b6163e37b`, Modeling `95d83d26d8b492f246beb1044d8bd7c1cbc6e07a` and Plugins `e9dda2f30a55eb207f7f4285c0121b2a0b62068f` plus the release replay at `5d650b432525de05e909c8bef2b696b6d59eaae0`. Reassess on a change of mandate, governing decisions, baseline, inputs or trust boundary. Final inventory, movement, release history qualification, behavioral parity and cutover stay with #4–#8.

## Local verification, 23 December 2026

### Toolchain and provenance

The macOS ARM64 host used Node 24.24.0, npm 11.21.3, Yarn 4.19.0, Nx and Devkit 24.1.1, TypeScript 6.0.3 and Rust/Cargo 1.100.1. Community uses Nx 24.0.6 and Yarn 4.18.1. Its Nx version predates the plugin's supported peer range. This workspace retains the scaffold's Nx and Yarn versions and matches the [Plugins comparison](https://github.com/anarchitects/anarchitecture-plugins/blob/e9dda2f30a55eb207f7f4285c0121b2a0b62068f/tools/testing/rust-governance/README.md). Vite 8.0.9, vite-plugin-dts 4.5.4 and Vitest 4.0.18 match Community.

The [npm archive](https://registry.npmjs.org/@anarchitects/nx-rust/-/nx-rust-0.0.3.tgz) matched npm integrity and both attestation subjects. Its SHA-512 is

```text
d709a6bbc449d8a95a9b50312f6f075f7a054bbf19dbd289bdadf12d1f8c6249370a53c3bec96c58ff3e70b19286ac0f0795a73d645405ec2a13522e9638de8b
```

An isolated npm install with scripts disabled and `npm audit signatures` verified registry signatures and attestations. The SLSA workflow points to [publish.yml, run 51162889277](https://github.com/anarchitects/anarchitecture-plugins/actions/runs/51162889277/attempts/1) on [nx-rust@0.0.3](https://github.com/anarchitects/anarchitecture-plugins/releases/tag/nx-rust%400.0.3), matching GitHub and local Git commit `e9dda2f30a55eb207f7f4285c0121b2a0b62068f`. The npm and Yarn plugin directories compared equal. For initial resolution only, Yarn's age gate allowed this exact verified descriptor through `YARN_NPM_PREAPPROVED_PACKAGES`. No persistent exemption was added. Immutable installation passed with zero unmet peers. Yarn's version-specific package extensions forward missing peers through the Nx plugins. Recheck them on upgrades.

### Lint and formatting

Nx invokes Oxlint 1.99.0 and detects Oxfmt 0.72.0 from the existing config. Compared Community's effective TS and MJS rule sets with Oxlint's printed configuration and enabled the missing available equivalents. The Oxlint parser rejected a legacy octal literal. The Nx boundaries bridge rejected a relative cross-project import. Its transitive ESLint API supplies the rule implementation. No ESLint target runs.

Oxlint skips JSON. The workspace test uses the same Nx dependency resolver as Community's manifest check and verifies that both declared and inferred runtime dependencies remain empty. A temporary undeclared `tslib` import failed this check and removing it restored success. Review the dependency contract if Core gains a runtime dependency. The isolated Core lint run reported 13 warnings across seven spreads, five intentionally missing type exports and one non-null assertion. Review mechanical changes separately in #5. No Core source was reformatted.

### Workspace results

The [qualification target](../tools/workspace/qualify.mjs) uses a temporary offline Yarn install so the nested workspace locator can be added without modifying this lockfile. It checks the original Cargo workspace profile, the unchanged Cargo lock and the graph below.

| Project              | Source under `packages/governance/core` | Owner and observed order                                                                                               |
| -------------------- | --------------------------------------- | ---------------------------------------------------------------------------------------------------------------------- |
| governance-core-rust | rust                                    | Default Cargo member. Explicit release library producer writes the rlib in its own dist/native.                        |
| governance-core-napi | bindings/napi                           | Private binding depends on the library. Its explicit build stages governance-core.node in its own dist/native.         |
| governance-core      | .                                       | Vite builds the facade and declarations. Native checks and local packing require both the JS build and staged binding. |

Rust edits selected all three projects, binding edits selected the binding and npm project, and facade edits selected only npm. Cargo manifest, lock and toolchain edits selected all three. Inferred checks, release compilation, Clippy, rustfmt and the binding test ran uncached. Community's explicit build, semantic test and archive targets retained ownership where names overlap. No opt-in addon replacement or new caching was needed.

The local run passed 19 Core tasks, including 164 Vitest tests in 24 files, five Rust integration tests, one doctest, the native conformance and callback check, crate verification and local npm packing. In a separate scratch run, removing the staged rlib and addon and repeating `test-native-binding` restored both identical SHA-256 digests with three cache hits and fresh binding verification. Retain the explicit Community producers for rollback. Direct Cargo operation remains independent of Nx.

### Owner validation

On 23 December 2026, Johan validated this report of the local workspace checks for #3. Final verification of the extracted Core packages remains part of #7.

### Handoff

- **#4 and #5** pin the effective inventory, preserve the original root and import matching membership, sources, tools, notices, lock and history together. Keep the semantic crate as the sole default member. Update Yarn and TypeScript references. Retire the temporary projection when the actual workspace takes over.
- **#6** must verify reachable history and replay both the no-op and historical changelog per the [release comparison](https://github.com/anarchitects/anarchitecture-plugins/blob/5d650b432525de05e909c8bef2b696b6d59eaae0/tools/testing/rust-release/governance.md). The source tags governance-core@0.4.5 and governance-core-rust@0.0.1 point to `e7c81fe195cdbbb227379e06fc5581461c3083d0`. These tags have not moved to this repository.
- **#7** must repeat the installed artifact, Linux x64 fallback, native callback, consumer and rollback checks on the actual extraction. The local development pack and Git-archive-based crate lack full distribution provenance. No published artifact equivalence, hosted CI, cloud attribution, distributed execution or cutover is claimed.
