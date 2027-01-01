# Governance Foundation

Governance Foundation maintains Governance Core, the [native agov CLI](packages/governance/cli/README.md)
and the [JavaScript API and Node.js host](packages/governance/cli-js/README.md).
Install [agov from crates.io](https://crates.io/crates/anarchitects-governance-cli).
Existing npm commands, imports and adapter configurations still work.
[Community](https://github.com/anarchitects/anarchitecture-community)
maintains the existing non-Nx integrations. The [native dbt integration](packages/governance/cli/README.md#run-an-independently-installed-adapter)
installs separately from [crates.io](https://crates.io/crates/anarchitects-governance-dbt/0.0.1).
The [Python dbt host](packages/governance/host-dbt/README.md) runs independently
of `agov`. Both hosts use the [shared Rust runtime](packages/governance/runtime)
and the same separately installed integration. See the [dbt migration guide](docs/dbt-migration.md)
for host versions, availability, policy defaults, supported JavaScript APIs and rollback.
Core publication remains disabled under
[#25](https://github.com/anarchitects/anarchitecture-governance/issues/25).

The [Community baseline](docs/community-baseline.md) pins the source, published
archives, extraction inventory and consumer checks for the move.
The [extraction report](docs/core-extraction.md) maps the imported history,
local differences and verification results.
The [release readiness report](docs/release-readiness.md) covers registry history,
Nx and Cargo rehearsals and the controls for the next genuine release.
The [cutover record](docs/core-cutover.md) covers ownership, consumer continuity
and rollback.
The [Foundation roadmap](docs/core-backlog.md) connects native Rust delivery
with executable architecture governance. The optional
[architecture integration](packages/governance/architecture/README.md) projects
reviewed intent and maps it to independently observed inventories.
The [Bitol Rust library](packages/governance/bitol/README.md) checks host-supplied JSON.
In the [Orchard example](docs/bitol-orchard.md#run-the-example),
Modeling checks graph structure and can validate and compare snapshots
with the [published ODCS and ODPS Method Packs](docs/bitol-orchard.md#run-with-the-published-method-packs).
Governance checks teams, port dependencies, contract pins and field compatibility.
[Nx Governance](docs/core-backlog.md#nx-governance)
extends native Nx capabilities and stays in [Plugins](https://github.com/anarchitects/anarchitecture-plugins).
The [delivery board](https://github.com/orgs/anarchitects/projects/31/views/1)
tracks current work and the [milestone view](https://github.com/orgs/anarchitects/projects/31/views/2)
groups issues by outcome.

## Verify the workspace

Use Node 24.24.0, Corepack, Yarn 4.19.0, Python 3.11+ for the verification
tools and Rust/Cargo 1.100.1 with Clippy and rustfmt.
The repository pins Nx 24.2.1 and TypeScript 6.0.3. From the repository root run

```sh
export NX_NO_CLOUD=true
yarn install --immutable
cargo fetch --locked
yarn nx sync:check
yarn nx format:check --all
yarn nx run workspace-checks:test
```

The test builds, typechecks and lints the verification tools, then checks the
resolved Nx graph, Cargo membership, import boundaries and commit conventions.
The [Rolling Validated Baseline](docs/rolling-validated-baseline.md) compares
upstream metadata daily. Run the suggested compatibility checks separately.
Run the TypeScript checks and the independent Rust suite with

```sh
yarn nx run-many -p governance-core -t build lint test typecheck
yarn nx run governance-core-rust:cargo-test
yarn nx run governance-architecture-rust:test
yarn nx run governance-bitol-rust:test
yarn nx run governance-runtime-rust:test
yarn nx run governance-cli-rust:test
yarn nx run governance-dbt-rust:test
# Python host development uses uv and Python 3.11+ for the test suite.
yarn nx run governance-host-dbt:test
yarn nx run governance-host-dbt:build
yarn nx run-many -p governance-cli -t lint test build typecheck
```

[Core](packages/governance/core/README.md) exposes the JS implementation
through its built entry. The [semantic crate](packages/governance/core/rust/README.md)
is the default Cargo member. Rust-only consumers can use `cargo test --frozen`
after fetching the locked dependencies, without installing Node or Nx.

To stage the test addon and its Rust library on a native host, run

```sh
export NX_NO_CLOUD=true NX_DISABLE_REMOTE_CACHE=true NX_DAEMON=false
yarn nx run governance-core-napi:node-prepare
```

The [compatibility matrix](docs/agov-compatibility.md#ci-coverage-for-core-and-agov)
uses this target. Linux and Windows compile these registry selections fresh.
The portable npm package continues to use WASM there.

## Qualify local packages

On macOS ARM64 with the Apple SDK, Python 3.11.4+ and npm 11, install
the `wasm32-unknown-unknown` target for Rust 1.100.1 and the matching
`wasm-bindgen` CLI 0.2.130. Put the executable on `PATH` or set
`WASM_BINDGEN` to its absolute path. Then run

```sh
NX_NO_CLOUD=true yarn nx run workspace-checks:qualify-core
```

The check uses this checkout and preloaded dependencies offline. It verifies
affected selection, build order, the native and WebAssembly bindings, callbacks,
the public types and both packed artifacts in temporary consumers. No sibling
checkout is required. The [reviewed local cache](docs/core-parity.md#nx-rust-007-integration)
covers the two native compile steps on this host. To repeat just the archive
checks with that cache, run

```sh
export NX_NO_CLOUD=true NX_DISABLE_REMOTE_CACHE=true NX_DAEMON=false
yarn nx run governance-core:test-portable-candidate
yarn nx run governance-core-rust:test-cargo-candidate
```

The portable package is `dist/governance-core-portable/anarchitects-governance-core-<version>.tgz`.
The original macOS-only development pack remains under `dist/governance-core-candidate`.
Cargo writes `packages/governance/core/rust/dist/package/anarchitects-governance-core-0.0.3.crate`.
All three are private verification artifacts. See the [0.4.4 reference](docs/governance/core-0.4.4-reference.md)
for independent replay against the rollback version.

The [parity report](docs/core-parity.md) covers the Rust bindings,
legacy JavaScript behavior, Community consumers, Python/dbt handoff, Nx
probe and rollback. It includes the prerequisites for the manual
`workspace-checks:qualify-parity` and `workspace-checks:test-invalidation` tasks.

See [workspace evidence](docs/workspace-review.md), [contributing](CONTRIBUTING.md),
[ownership](OWNERSHIP.md) and [security](SECURITY.md).

## License

Governance Foundation uses the [Apache License, Version 2.0](LICENSE).
See [NOTICE](NOTICE) for attribution. Third-party material retains its own
licenses and notices.
