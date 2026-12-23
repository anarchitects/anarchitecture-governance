# Governance Foundation

This private workspace prepares the extraction of Governance Core from
[Community](https://github.com/anarchitects/anarchitecture-community).
Community remains the only development and release source until accepted cutover.
Use the published npm package or crate for consumers.

The [Community baseline](docs/community-baseline.md) pins the source, published
archives, extraction inventory and consumer checks for the move.

## Verify the workspace

Use Node 24.24.0, Corepack, Yarn 4.19.0 and Rust/Cargo 1.100.1 with Clippy and rustfmt.
The repository pins Nx 24.1.1 and TypeScript 6.0.3. From the repository root run

```sh
export NX_NO_CLOUD=true
yarn install --immutable
yarn nx sync:check
yarn nx format:check --all
yarn nx run workspace-checks:test
```

The test builds, typechecks and lints the verification tools, then checks the
resolved Nx graph, Cargo membership and commit conventions. The root Cargo
workspace is virtual. Its member list stays empty until [#5](https://github.com/anarchitects/anarchitecture-governance/issues/5)
brings the two crates and their lockfile across together. The normal checks
need no other checkout.

## Exercise Core before extraction

On macOS ARM64, provide the Apple SDK, Python 3.11+, npm 11 and a local
Community Git repository containing `9285dc5d9a8e96aa9554b7a58e82225b6163e37b`.
Preload the locked Cargo registry dependencies from a clean checkout of that revision.
Set `COMMUNITY_REPO` if the checkout is elsewhere.

```sh
export COMMUNITY_REPO=../anarchitecture-community
cargo fetch --locked --manifest-path "$COMMUNITY_REPO/Cargo.toml"
NX_NO_CLOUD=true yarn nx run workspace-checks:qualify-core
```

The target reads committed files into a temporary directory, omits the former
ESLint config and installs the workspace toolchain offline. It activates the
original Cargo members, checks affected selection and build order, runs the
TypeScript and Rust suites, exercises the native facade and packs a local
candidate. It removes its temporary directory on exit. No Core code is written
to this checkout. The development archive is specific to macOS ARM64.

See [workspace evidence](docs/workspace-review.md), [contributing](CONTRIBUTING.md),
[ownership](OWNERSHIP.md) and [security](SECURITY.md).
