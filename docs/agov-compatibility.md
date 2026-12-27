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
- Python dbt host 0.0.10 retains its pinned npm runtime. The
  [standalone Python host](../packages/governance/host-dbt/README.md)
  embeds the shared Rust runtime through PyO3 and supports explicit rollback.
  Neither host requires the other. Nx integration stays in Plugins.

## Migration and known differences

For dbt, [compare rule defaults and consumer contracts](dbt-migration.md)
before switching an existing wrapper. The same score and exit code can mask
different violations.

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
the returned report a second time. Manual input and registered executable
integrations run independently of the bridge. TypeScript
[#35](https://github.com/anarchitects/anarchitecture-governance/issues/35), Bitol
[#32](https://github.com/anarchitects/anarchitecture-governance/issues/32),
fallback convergence [#36](https://github.com/anarchitects/anarchitecture-governance/issues/36)
and the [Community CLI backlog](core-backlog.md#ownership-after-8) remain separate.

## Executable integration contract

The source implementation of [#56](https://github.com/anarchitects/anarchitecture-governance/issues/56)
uses dynamic composition so adding a new integration requires no build or
release of agov. The [dbt example](../packages/governance/cli/README.md#run-an-independently-installed-adapter)
uses a process target in the same package as the adapter and extension.
This interface carries evidence and contributions. The operator-facing
command, Core evaluation and output remain in agov.

Select one integration with `--adapter` or `adapter`. For IDs containing
lowercase ASCII letters, digits and hyphens, agov checks the corresponding
`AGOV_ADAPTER_<NAME>` variable. For example, `sample-plugin` uses
`AGOV_ADAPTER_SAMPLE_PLUGIN`. An absolute path registers a trusted program.
No shell, project-provided command or executable search is involved.
An unregistered name continues to the optional npm host. A registered
integration supplies its own extension and cannot be mixed with JS extensions.

Each operation starts a fresh process with no arguments. Read one UTF-8 JSON
object to EOF on stdin. Write one JSON object on stdout and exit 0, including
for structured errors. The host checks the protocol, adapter ID and operation
on every reply. Empty, malformed, incompatible or incomplete replies and
nonzero process exits fail the invocation with exit 3. Child stderr is
discarded. Return diagnostics in the JSON reply.

```json
{
  "protocol": "agov.integration/1",
  "adapter": "sample-plugin",
  "operation": "extract",
  "input": { "root": "/project", "base": "/config", "options": {} }
}
```

```json
{
  "protocol": "agov.integration/1",
  "adapter": "sample-plugin",
  "operation": "extract",
  "result": {
    "adapterResult": {
      "workspaceName": "demo",
      "nodes": [{ "id": "one" }],
      "relations": [],
      "diagnostics": []
    }
  }
}
```

1. **Extract** receives absolute project root, config directory (or working
   directory) and `adapterOptions[id]`. Return a Core adapter result with
   unique node IDs, known relation endpoints and diagnostics. An optional
   `result.defaultProfile` supplies defaults that the runtime validates and applies
   before validating the resolved policy. Core normalizes the evidence.
   Workspace validation, inspection and dependency queries stop here.
2. **Interpret** uses the same envelope with `operation` set to `interpret`.
   Its input contains the normalized `workspace`, resolved `profile` and
   `options` from `extensionOptions[id]`. Return a `result` containing
   `classifications` keyed by node ID and arrays of `diagnostics`,
   `capabilities`, `violations`, `signals`, `measurements` and
   `recommendations`. Use empty objects and arrays for absent contributions.
   Classifications may fill gaps on existing nodes. The host rejects unknown
   subjects and changes to existing values. Core evaluates policy, merges
   signals and calculates health once. The CLI determines the policy exit.

On failure replace `result` with `error` containing `code`, `message` and
optional `diagnostics`. Use `invalid_config` for setup errors (2),
`workspace_load_failed` for extraction failures (3) and `extension_failed`
for interpretation failures (3). Workspace validation reports invalid
evidence with diagnostics on stdout and exit 2. Integration protocol version,
dbt expansion version and the Python runtime contract evolve independently.

The [shared runtime](../packages/governance/runtime) limits each process
exchange to 30 seconds and 64 MiB of stdout, including time spent writing
the request. Cancellation, timeout or excessive output terminates and reaps
the worker. The CLI returns exit 3 with `agov.cli.adapter_cancelled`,
`agov.cli.adapter_timeout` or `agov.cli.adapter_output_limit`. Python maps
these execution failures to exit 2. Neither host reports a completed check.

## Verify locally

Use the [pinned workspace tools](../README.md#verify-the-workspace) and run

```sh
export NX_NO_CLOUD=true
yarn nx run governance-cli-rust:test
yarn nx run governance-cli-rust:cargo-build
```

The Rust plugin infers the CLI, runtime and dbt tests and the runtime build.
These tasks use Core's portable `cargo-build-dev` target. Core's separate
`cargo-build` stages the release library for the Apple SDK build.
The CLI and dbt adapter keep explicit frozen Cargo builds so the parity checks
and Python host tests can run their binaries from `target/debug`.
The root Cargo default remains Core. With locked dependencies available,
the native CLI suite alone runs with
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

## Trace a Core migration with agov

This example uses the **unreleased** CLI, runtime and Core together.
The registry CLI 0.0.2 and runtime and Core 0.0.1 lack this path.
See the [CLI input reference](../packages/governance/cli/README.md#assess-an-environment-unreleased)
and [Core subject contract](../packages/governance/core/rust/README.md#choosing-an-assessment-subject-in-the-development-checkout).

Use a single workspace to review one inventory against a profile. Choose
an environment when the question spans independently produced records.
The [synthetic migration](../packages/governance/core/rust/tests/fixtures/core-migration.json)
connects seven inventories. Follow these explicit links to trace one claim.

```text
architecture/core  --implemented-by-->  code/core
code/core          --packaged-as----->  repository/core
repository/core    --tested-by------->  ci/run-42
```

Each pair names a workspace and a local node. The same local ID in
three inventories implies no relationship on its own.

### Run both assessments

Use a prepared [development workspace](../README.md#verify-the-workspace)
with a POSIX shell and jq 1.6 or newer. From the repository root, build
once and split the fixture into independent outputs in a fresh directory.
Only the manual profile needs a nonempty layer list.

```sh
NX_NO_CLOUD=true yarn nx run governance-cli-rust:cargo-build
agov="$PWD/target/debug/agov"
fixture="$PWD/packages/governance/core/rust/tests/fixtures/core-migration.json"
demo="$(mktemp -d)"
cd "$demo"
for id in architecture ci code data issues planning repository; do
  jq -e --arg id "$id" '.environment.inventories[] | select(.workspace.id == $id) | .workspace' \
    "$fixture" > "$id.json"
done
jq '.environment | {
  version, id, asOf, links, requirements,
  sources: [.inventories[] | {sourceId, revision, authority, path: (.workspace.id + ".json")}],
  profiles: (.inventories | map(select(has("profile")) | {key: .workspace.id, value: .profile}) | from_entries)
}' "$fixture" > environment.json
jq '{schemaVersion: 1, workspace: {id, name, root}, nodes, relations}' code.json > workspace.json
jq '.profiles.code | .layers = ["app"]' environment.json > profile.json
"$agov" assess --workspace workspace.json --profile profile.json --format json --output local.json
"$agov" assess --environment environment.json --output composed.json
jq '.assessment | {profile, violations}' local.json
jq '{status, sources: [.environment.inventories[] | {sourceId, revision}],
     links: .environment.links, coverage,
     local: [.assessments[] | {workspaceId, profile: .assessment.profile,
       findings: .assessment.violations}]}' composed.json
```

Both commands exit 0. Look for `ownership-presence` on `core` in the
`project-ownership` assessment. Only `code` at `commit-7` receives a score.
The `package` and `tests` requirements are `covered`. Inspect the actual
test report too. Its conclusion is `failure`. Coverage establishes the
presence of the requested evidence and says nothing about conformance.

```sh
jq '.environment.inventories[] | select(.workspace.id == "ci")
    | .workspace.nodes[] | select(.id == "run-42") | .evidence' composed.json
jq '.sources |= reverse' environment.json > reversed.json
"$agov" assess --environment reversed.json --output repeated.json
cmp composed.json repeated.json
```

### Compare independent outcomes

Run these variants from the same directory. Each starts from the original
manifest or inventory. Existing output files are overwritten.

```sh
jq '(.nodes[] | select(.id == "run-42").evidence) = []' ci.json > missing.json
jq '(.sources[] | select(.sourceId == "github-actions").path) = "missing.json"' \
  environment.json > incomplete.json
"$agov" assess --environment incomplete.json --output gaps.json
jq '{status, success, coverage}' gaps.json

jq '(.links[] | select(.id == "validation").to.nodeId) = "missing"' \
  environment.json > broken.json
"$agov" assess --environment broken.json --output invalid.json || echo "exit $?"
jq '{status, diagnostics}' invalid.json

jq '.profiles.code.rules["ownership-presence"].severity = "error"' \
  environment.json > strict.json
"$agov" assess --environment strict.json --output failed.json || echo "exit $?"
jq '{status, success, findings: .assessments[0].assessment.violations}' failed.json
```

| Change                      | Result                                                                                | Exit |
| --------------------------- | ------------------------------------------------------------------------------------- | ---- |
| Remove the CI sample        | `unverified` with `missing-evidence` for `tests`. The local warnings remain.          | 0    |
| Break the `validation` link | `invalid` with `unknown-node` at the link target. Core withholds partial assessments. | 2    |
| Raise ownership severity    | `covered` with `success: false` and a local ownership error.                          | 1    |

## CI coverage for Core and agov

The [compatibility workflow](../.github/workflows/compatibility.yml) checks
Linux, macOS and Windows on x64 and ARM64. Each of the six runners tests the
Rust Core and CLI packages together, then unpacks the CLI crate outside the
workspace. The composition preview needs APIs absent from Core and runtime
0.0.1. Only the extracted test copy uses Cargo path patches for these two
libraries from the checked-out commit. It resolves the patches offline,
then tests and installs with a frozen lockfile. Remove the patches when
the CLI pins published versions with composition support. The independent
release workflow still requires registry dependencies.
The job tests and installs `agov`, installs
the dbt process separately from source and builds
a temporary Node-API binding from source. Node.js [LTS lines](https://github.com/nodejs/Release#release-schedule)
22, 24 and 26 each run against the same binaries on that host. Each step
checks the actual Node platform, architecture, major version and LTS status.
The [runtime checks](../tools/parity/compatibility.mjs) replay Core conformance
cases and callback checks on both JavaScript and the native facade. They also
exercise manual and dbt assessments without Node on PATH and a controlled Node
host that returns a nonzero exit code.

On pull requests, Nx selects Core and CLI changes before allocating the
[standard runners](https://docs.github.com/en/actions/reference/runners/github-hosted-runners).
Main and uncertain comparisons run the full matrix. One Linux job builds
the JavaScript bundle with the pinned workspace toolchain and shares only
the compiled JavaScript for one day. Platform jobs use Cargo directly to
exercise native consumers independently of Nx and the macOS packaging tasks.
These checks do not change the published package's native selection rules.

## Distribution boundary

The released CLI 0.0.1 predates executable integrations. Cargo uses
the local Core path for development and pins the packaged CLI to
[`anarchitects-governance-core` 0.0.1](https://crates.io/crates/anarchitects-governance-core/0.0.1).
The first CLI release uses its own tag (`governance-cli-rust@0.0.1`).
Only the CLI manifest permits publication to crates.io. Packaging directly
from the reviewed commit preserves the Git revision in the archive.
CLI 0.0.2 adds [runtime 0.0.1](https://crates.io/crates/anarchitects-governance-runtime/0.0.1).
Rehearse from a clean checkout without publishing credentials.

```sh
cargo publish --dry-run --locked --registry crates-io -p anarchitects-governance-cli
```

Compare the archive with the reviewed source, then install it outside the
workspace and run the [quick start](../packages/governance/cli/README.md#check-a-workspace).
Follow the [host release guide](host-releases.md) for the signed record and
protected upload.
After publication, verify the registry archive, rendered README and fresh install.

## npm maintenance

Governance maintains [the Node.js host and API](../packages/governance/cli-js/README.md)
from [Community 0.6.4 source](https://github.com/anarchitects/anarchitecture-community/tree/db7c91854ea7eebf8ed3983cf8e99e9deff476ab/packages/governance/cli).
The published [npm 0.6.1 package](https://www.npmjs.com/package/@anarchitects/governance-cli/v/0.6.1)
remains available for imports, adapter execution and rollback. Later source versions
and their history stay in Community. Continue that version line on the next authorized
npm release. This transfer neither releases 0.6.4 nor changes npm access.

Use the [native crate](https://crates.io/crates/anarchitects-governance-cli)
for standalone execution. To revert an invocation, call the existing local npm
command and keep the same input documents. The two distributions have independent
versions and both install a command named `agov`.
