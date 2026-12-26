# Native agov compatibility

[Command reference and migration](../packages/governance/cli/README.md) ·
[Governance #33](https://github.com/anarchitects/anarchitecture-governance/issues/33) ·
[Core and host boundaries](https://github.com/anarchitects/anarchitecture-community/blob/main/docs/adr/0003-governance-core-adapter-extension-host-boundaries.md)

## Released contract

The comparison uses [@anarchitects/governance-cli 0.6.1](https://www.npmjs.com/package/@anarchitects/governance-cli/v/0.6.1)
with npm Core 0.4.4 and the [release source](https://github.com/anarchitects/anarchitecture-community/tree/bdee2baae606f224ed0e76c431dde118db73f866/packages/governance/cli).
Community's later 0.6.4 manifest is a source reference. The installed 0.6.1
executable and public exports determine the baseline.

- The [command table](../packages/governance/cli/README.md#command-reference)
  lists all ten commands, filters, discovery order, formats and exit codes.
  Both assessment commands gate on error violations. Queries filter completed
  results. They never recompute the workspace health over the filtered subset.
- Manual files use schema version 1 with a nested workspace header. Explicit
  JSON or YAML paths, standalone JSON profiles and optional host configuration
  remain separate. The CLI owns file validation, diagnostic paths, output and
  process status. Rust Core owns normalization and assessment. The native
  package has no npm, Node-API or Nx runtime dependency.
- The [consumer checks](../tools/parity/consumers.mjs) invoke the installed
  npm executable for TypeScript and dbt. The [host test](../packages/governance/cli-js/src/cli-boundary.spec.ts)
  checks the binary and public entry point. The Community and Plugins package
  search found boundary tests and compatibility inventories, with no external
  production imports of the CLI in those trees. Downstream users can still
  import the npm root. It supplies the ten `runAgov*` command functions,
  `runAgovCli`, parsing and resolution helpers, workspace and profile loaders,
  failure classes, exit constants and TypeScript types. Keep that route for
  in-process consumers, injected adapters, callbacks and executable extensions.
- The Python dbt host uses its pinned runtime and JSON handoff independently
  of agov. It does not import the CLI. Keep this workflow intact. Nx execution
  and integration stay in Plugins.

## Migration and known differences

Install the crate in an isolated prefix. Run both binaries against the same
inputs and compare JSON, diagnostics and exit status. Change the executable
path in automation once the relevant results agree. Keep the npm command
available for rollback. Neither `npx agov` nor existing JavaScript imports
automatically switch to this executable.

The native version is the Cargo package version. The released npm binary's
`--version` failed with `agov.cli.unhandled_error` in the reference installation.
Native help, table columns, Markdown, key order, diagnostic wording and string
ordering can differ. The native parser rejects malformed config field types,
non-integer limits and a configured workspace combined with an explicit
adapter. Choose one mode. Use unambiguous JSON-compatible YAML values.
Generated graph signal IDs and timestamps vary by invocation.

For npm integrations, opt in with `AGOV_NODE_CLI` as described in the
[host instructions](../packages/governance/cli/README.md#use-existing-javascript-integrations).
The CLI passes the entire request to that host once. This preserves package
resolution, scoped options, activation, extension diagnostics and the host's
existing Core route. The native host never imports a JS package or assesses
the returned report a second time. Without the bridge, supply a manual file.
Native dbt [#34](https://github.com/anarchitects/anarchitecture-governance/issues/34)
and TypeScript [#35](https://github.com/anarchitects/anarchitecture-governance/issues/35)
can supply evidence to the same host through explicit composition. Bitol
[#32](https://github.com/anarchitects/anarchitecture-governance/issues/32),
fallback convergence [#36](https://github.com/anarchitects/anarchitecture-governance/issues/36)
and the [Community CLI backlog](core-backlog.md#ownership-after-8) remain separate.

## Verify locally

Use the [pinned workspace tools](../README.md#verify-the-workspace) and run

```sh
export NX_NO_CLOUD=true
yarn nx run governance-cli-rust:test
yarn nx run governance-cli-rust:cargo-build
```

Nx infers the Core dependency and Rust check, lint, format and release build
targets. The CLI's uncached dev build and test use frozen Cargo directly to
avoid Core's separate Apple SDK staging task. The root Cargo default remains
Core. With locked dependencies available, the native suite alone runs with
`cargo test --frozen -p anarchitects-governance-cli`.

For the optional reference comparison, point `NPM_AGOV` at the trusted
0.6.1 executable installed separately. The fixtures live with the npm host.

```sh
python3 tools/parity/cli.py target/debug/agov "$NPM_AGOV" \
  packages/governance/cli-js/tests/fixtures/standalone-cli/non-nx
```

The initial comparison matched 57 JSON results, streams and exit codes across
valid JSON, valid YAML, policy failure, malformed profile and invalid workspace
fixtures. It checks presence of timestamps and graph signal IDs before omitting
their run-specific values. The native process runs with an empty search path.
Clean source installs and the eight command tests passed on macOS ARM64 and
Linux ARM64 (Debian Bookworm, glibc) with Rust 1.100.1.

The integration checks used the [existing consumer setup](../tools/parity/matrix.mjs)
and the installed npm host. The TypeScript workspace fixture produced extension
measurements and exit 0 with adapter 0.4.2 and extension 0.2.2. The dbt project
fixture produced extension measurements and exit 1 with adapter 0.1.10,
the existing adapter wrapper and extension 0.1.11. The npm root's inspect,
check and assess functions also ran directly. The [Python handoff](../tools/parity/host.py)
succeeded for host/runtime pairs 0.0.10/0.1.8 and 0.0.11/0.1.9 (source).
Both produced the same node IDs as the dbt CLI assessment.

## CI coverage for Core and agov

The [compatibility workflow](../.github/workflows/compatibility.yml) checks
Linux, macOS and Windows on x64 and ARM64. Each of the six runners tests the
Rust Core and CLI packages together, then unpacks the CLI crate outside
the workspace. It tests and installs `agov` against published Core and builds
a temporary Node-API binding from source. Node.js [LTS lines](https://github.com/nodejs/Release#release-schedule)
22, 24 and 26 each run against the same binaries on that host. Each step
checks the actual Node platform, architecture, major version and LTS status.
The [runtime checks](../tools/parity/compatibility.mjs) replay Core conformance
cases and callback checks on both JavaScript and the native facade. They also
exercise the installed CLI without Node on PATH and with a controlled Node
host that returns a nonzero exit code.

On pull requests, Nx selects Core and CLI changes before allocating the
[standard runners](https://docs.github.com/en/actions/reference/runners/github-hosted-runners).
Main and uncertain comparisons run the full matrix. One Linux job builds
the JavaScript bundle with the pinned workspace toolchain and shares only
the compiled JavaScript for one day. Platform jobs use Cargo directly to
exercise native consumers independently of Nx and the macOS packaging tasks.
These checks do not change the published package's native selection rules.

## Distribution boundary

Use the locked source build until the first registry release. Cargo uses
the local Core path for development and pins the packaged CLI to
[`anarchitects-governance-core` 0.0.1](https://crates.io/crates/anarchitects-governance-core/0.0.1).
The first CLI release uses its own tag (`governance-cli-rust@0.0.1`).
Only the CLI manifest permits publication to crates.io. Packaging directly
from the reviewed commit preserves the Git revision in the archive.
No CI job tags or uploads the crate.

From a clean checkout without publishing credentials, rehearse packaging
and verification without uploading anything.

```sh
cargo publish --dry-run --locked --registry crates-io -p anarchitects-governance-cli
```

Compare the archive with the reviewed source, then install it outside the
workspace and run the [quick start](../packages/governance/cli/README.md#check-a-workspace).
Follow the [release controls](release-readiness.md#from-rehearsal-to-an-authorized-release)
for the signed record and separate owner decisions on the tag and first upload.
After publication, verify the registry archive, rendered README and fresh install.

## npm maintenance

Governance maintains [the Node.js host and API](../packages/governance/cli-js/README.md)
from [Community 0.6.4 source](https://github.com/anarchitects/anarchitecture-community/tree/db7c91854ea7eebf8ed3983cf8e99e9deff476ab/packages/governance/cli).
The published [npm 0.6.1 package](https://www.npmjs.com/package/@anarchitects/governance-cli/v/0.6.1)
remains available for imports, adapter execution and rollback. Later source versions
and their history stay in Community. Continue that version line on the next authorized
npm release. This transfer neither releases 0.6.4 nor changes npm access.

Use the [native 0.0.1 crate](https://crates.io/crates/anarchitects-governance-cli/0.0.1)
for standalone execution. To revert an invocation, call the existing local npm
command and keep the same input documents. The two distributions have independent
versions and both install a command named `agov`.
