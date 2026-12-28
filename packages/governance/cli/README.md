# agov

Use `agov` to inspect dependencies and check a workspace against a governance
profile locally or in CI. The `anarchitects-governance-cli` crate installs a single
executable that embeds `anarchitects-governance-core` 0.0.3. You only need
Node.js for [JavaScript integrations](#use-existing-javascript-integrations).

## Install agov 0.0.4

Use Rust 1.100.1, Cargo and a system linker. The native CLI targets Linux
(glibc), macOS and Windows on x64 and ARM64. These POSIX shell commands use
a fresh directory so you can keep an existing npm installation.

[Version 0.0.4 on crates.io](https://crates.io/crates/anarchitects-governance-cli/0.0.4)
adds [grouped remediation proposals](#group-remediation-proposals) and local
GitHub issue drafts to `agov plan`.

```sh
prefix="$(mktemp -d)"
cargo install --locked --version 0.0.4 anarchitects-governance-cli --root "$prefix"
agov="$prefix/bin/agov"
"$agov" --version
```

Expect `0.0.4`. On Windows use a fresh directory for `--root` and run
`bin\agov.exe` under that directory.

## Check a workspace

Try this in a fresh directory. The supplied workspace describes one node
without ownership or documentation. The profile permits missing ownership.

```sh
cd "$(mktemp -d)"
cat > governance.workspace.json <<'JSON'
{
  "schemaVersion": 1,
  "workspace": { "name": "shop" },
  "nodes": [{ "id": "cart", "classification": { "domain": "sales", "layer": "model" } }],
  "relations": []
}
JSON
cat > governance.profile.json <<'JSON'
{
  "name": "review",
  "layers": ["model"],
  "allowedDomainDependencies": { "sales": [], "*": [] },
  "ownership": { "required": false },
  "health": { "statusThresholds": { "goodMinScore": 85, "warningMinScore": 70 } },
  "metrics": { "domain-integrity": 1, "ownership-coverage": 1 }
}
JSON
"$agov" workspace validate
"$agov" profile validate
"$agov" inspect --project cart
"$agov" assess --include-top-signals
"$agov" check --format json --output result.json
```

Both validators should report `valid`. Inspection should list `cart`.
Expect a documentation warning for `cart` and exit 0 from `check`, with
`"success": true` in `result.json`. To see a validation
failure, change `schemaVersion` to 2 and run `"$agov" workspace validate`.
Expect exit 2 with an error at `/schemaVersion`. Restore version 1 to continue.

A successful check can contain warnings. Read `assessment.violations` and
`artifacts.diagnostics` before interpreting a score. A missing classification,
owner or diagnostic is no proof of compliance.

## Assess an environment

Use `--workspace` to apply one policy to a manual inventory. Use
`assess --environment` to follow explicit links across independent
inventories. This mode requires agov 0.0.3 or later.
See the [runnable migration example](https://github.com/anarchitects/anarchitecture-governance/blob/main/docs/agov-compatibility.md#trace-a-core-migration-with-agov)
for a comparison using the same executable.

Using the installed executable from the first example, try this in a fresh directory.

```sh
printf '%s\n' '{"id":"app","nodes":[{"id":"cart"}],"relations":[]}' > app.json
printf '%s\n' '{"id":"ci","nodes":[{"id":"run"}],"relations":[]}' > ci.json
cat > environment.json <<'JSON'
{
  "version": 1, "id": "shop", "asOf": "2026-01-02T00:00:00Z",
  "sources": [
    {"path":"app.json","sourceId":"code","revision":"commit-7","authority":"discovered"},
    {"path":"ci.json","sourceId":"checks","revision":"run-42","authority":"discovered"}
  ],
  "links": [{
    "id":"validation","kind":"tested-by","sourceId":"checks","revision":"run-42",
    "authority":"discovered","from":{"workspaceId":"app","nodeId":"cart"},
    "to":{"workspaceId":"ci","nodeId":"run"}
  }],
  "requirements": []
}
JSON
"$agov" assess --environment environment.json
```

Expect exit 0, both inventories and the `validation` link. Empty requirements
give `status: "not-assessed"`. The optional `profiles` object maps workspace
IDs to inline profiles. Omitting it leaves `assessments` empty. Only selected
inventories receive policy findings and scores. The
[Core contract](https://github.com/anarchitects/anarchitecture-governance/blob/main/packages/governance/core/rust/README.md#choosing-an-assessment-subject)
defines qualified links, evidence requirements and coverage.

Source paths resolve relative to the manifest. Use trusted JSON files
with explicit workspace, node, relation and capability IDs. This mode skips
config, profile and adapter discovery. It accepts only `--format json` (the
default here) and `--output` alongside `--environment`.

Check `status` and `coverage` separately from `success`. Missing evidence
gives `unverified` and does not change the policy exit. A local error exits
1 even when coverage is `covered`. Broken references return `invalid` with
`diagnostics` and exit 2. A missing file exits 3 with error JSON on stderr.
Coverage alone cannot establish architecture conformance.

## Reconcile architecture intent

Use the same installed executable. Download the five synthetic files with
`curl` to an empty directory. These commands need no repository checkout.

```sh
inputs="$(mktemp -d)"
base=https://raw.githubusercontent.com/anarchitects/anarchitecture-governance/8a53930a66048e37aa1bddb7d4b60010f188ac21/packages/governance/cli/tests/fixtures/reconciliation
for file in environment plan checks implementation intent; do
  curl -fsSL "$base/$file.json" -o "$inputs/$file.json" || exit 1
done
set -- --environment "$inputs/environment.json" --plan "$inputs/plan.json"
"$agov" reconcile "$@"
"$agov" explain "$@" --expectation method-boundary --format markdown
"$agov" plan "$@" --fail-on none
```

Expect two satisfied checks and no recommendations. In a copy of the
fixture, change the `method-pack` relation in `implementation.json` from
`configured-extension` to `dependency`. Reconciliation now exits 1.
The explanation identifies the edge, and the advisory plan exits 0 with
a review suggestion. No command applies a change.

All three read the same explicit manifest and approved plan. They accept
`--format json` (default) or `--format markdown` and optional `--output`.
The default `--fail-on both` gates proven violations (1) and incomplete
verification (4). Select `violation`, `unverified` or `none` independently
of the report format. Configuration errors (2) and source failures (3)
always fail. A passing gate alone cannot establish compliance.
See the [plan, report and Nx examples](https://github.com/anarchitects/anarchitecture-governance/blob/main/docs/architecture-contracts.md#native-cli-workflow).

### Group remediation proposals

Starting with 0.0.4, `plan` groups related findings under `remediation`
and keeps individual `recommendations`. After changing the `method-pack`
relation to `dependency` above, run the installed executable with the same inputs.

```sh
"$agov" plan "$@" --fail-on none --format github --output draft.md
```

Expect a local Markdown issue draft with one proposed intervention and a
follow-up verification step. The CLI requests missing owner and location
details. It never creates an issue or grants a waiver. Use a distinct
path for the draft because `--output` replaces its destination. For a reviewed repository
path, impact, dependencies or an obsolete decision, supply
[`--remediation-context review.json`](https://github.com/anarchitects/anarchitecture-governance/blob/main/docs/architecture-contracts.md#plan-interventions-with-agov).
Use JSON for stable finding and proposal IDs. The existing gate still
evaluates all expectations.

## Command reference

Use `agov --help` or `agov <command> --help`. The workspace and profile commands below accept
`--config <path>`, `--format text|table|markdown|json` and `--output <path>`.
Text is their default. Environment and architecture modes use JSON by default. Output replaces the file and requires an existing parent
directory. Without `--output` the report goes to stdout. Document commands
run noninteractively, use local files and need no network or credentials.
Choose an unused output path because overwrites have no undo.

| Command              | Inputs    | Options and result                                                                                         |
| -------------------- | --------- | ---------------------------------------------------------------------------------------------------------- |
| `workspace validate` | Workspace | Schema issues or normalized workspace                                                                      |
| `profile validate`   | Profile   | Standalone profile validation and field paths                                                              |
| `inspect`            | Workspace | `--project`, `--domain`, `--layer`, `--type` select nodes and incident relations                           |
| `dependencies`       | Workspace | `--source`, `--target`, `--project` (either end), `--type static\|dynamic\|implicit\|unknown`              |
| `check`              | Both      | Full assessment and policy exit status for automation                                                      |
| `assess`             | Both      | Same gate, with optional `--include-top-signals`                                                           |
| `metrics`            | Both      | `--family`, `--metric` (ID or name), `--weakest N` limits the weakest list. Health remains workspace-wide. |
| `recommendations`    | Both      | `--priority high\|medium\|low`                                                                             |
| `signals`            | Both      | `--source`, `--type`, `--severity error\|warning\|info`                                                    |
| `violations`         | Both      | `--severity`, `--rule`, `--category`, `--project` (subject ID), `--source-plugin`                          |

### Resolve inputs

Use `--workspace <path>` for JSON, YAML or YML and `--profile <path>` for JSON.
Workspace commands accept `--root <dir>` or default to the current directory.
Command-line paths are relative to the current directory. Config paths are
relative to the config file. Flags override matching config values.
Choose one workspace source. Passing both `--workspace` and `--adapter`, or
passing `--adapter` while the config specifies `workspace`, exits with code 2.
Remove `workspace` from the config before selecting an adapter.

1. Pass `--config` or let agov look for `agov.config.json`, then
   `governance.config.json` at the explicit root, then in the current directory.
   For example, use `{"workspace":"inventory.yaml","profile":"policy.json","format":"json"}`.
   Config also supports `root`. Use the explicit `--output` flag for file writes.
2. With no explicit profile, check the resolved root for
   `tools/governance/profiles/default.json`, `tools/governance/profile.json`,
   `governance.profile.json`, then `agov.profile.json`.
3. With no explicit workspace or adapter selection, adapter candidates take
   precedence over conventional files. Otherwise agov checks
   `governance.workspace.json`, `agov.workspace.json`, then
   `tools/governance/workspace.json`. Set YAML paths explicitly.

Schema version 1 requires the nested `workspace.name`, `nodes` and `relations`.
Workspace ID defaults to the name and root to `.`. Give each node a unique
non-empty ID. Use relative paths and distinct node roots. Each relation names
a declared `sourceNodeId` and `targetNodeId`. For dependency queries use
`kind: dependency` and optionally `metadata.dependencyType`. Keep evidence,
classification, diagnostics and provenance on their original objects.

The profile example shows the required sections. Layer names must be unique.
Optional `allowedLayerDependencies` references declared layers. A `rules`
entry can set `enabled`, `severity` and rule-specific `options`. Standalone
profiles reject Nx overrides, legacy metric weights and unknown fields.

### Automate with JSON

These exits apply to workspace and profile commands. For the architecture
commands, see [Reconcile architecture intent](#reconcile-architecture-intent).

| Exit | Meaning                                                         |
| ---- | --------------------------------------------------------------- |
| 0    | Success, including queries over a failed assessment             |
| 1    | `check` or `assess` found an error-severity violation           |
| 2    | Usage, configuration, output failure or unsuccessful validation |
| 3    | Load, schema, assessment or host failure during execution       |

Read `command`, `success`, `assessment`, `graph` and `artifacts` for both gates.
Queries return their named data and a summary. Validation can return a report
with `success: false`, `errors` or `diagnostics` and exit 2. A profile that
cannot be read or parsed during validation produces a configuration error.
Execution errors use stderr JSON with `error.code`, `error.message` and optional
`error.details`. Use codes and field paths in automation. Avoid comparing
timestamps, generated signal IDs or human-readable text.

## Run an independently installed adapter

This example uses `agov.integration/1`, available from CLI 0.0.2.
Install the [dbt adapter](https://crates.io/crates/anarchitects-governance-dbt/0.0.1)
and register its executable in the environment of the process that runs agov.
The CLI has no dbt dependency. You can update the adapter separately.
The example uses a synthetic one-model project and needs neither Node.js
nor a dbt installation.

```sh
prefix="$(mktemp -d)"
cargo install --locked --version 0.0.4 anarchitects-governance-cli --root "$prefix/cli"
agov="$prefix/cli/bin/agov"
cargo install --locked --version 0.0.1 anarchitects-governance-dbt --root "$prefix/dbt"
export AGOV_ADAPTER_DBT="$prefix/dbt/bin/agov-adapter-dbt"
project="$prefix/project"
mkdir -p "$project/target"
cat > "$project/dbt_project.yml" <<'YAML'
name: shop
version: '1.0'
config-version: 2
profile: analytics
YAML
cat > "$project/target/manifest.json" <<'JSON'
{
  "metadata": {
    "project_name": "shop", "dbt_version": "1.8.0",
    "dbt_schema_version": "https://schemas.getdbt.com/dbt/manifest/v12.json"
  },
  "nodes": {
    "model.shop.orders": {
      "unique_id": "model.shop.orders", "resource_type": "model",
      "name": "orders", "package_name": "shop", "schema": "marts",
      "original_file_path": "models/orders.sql", "fqn": ["shop", "orders"]
    }
  },
  "sources": {}, "parent_map": {}, "child_map": {}
}
JSON
"$agov" assess --adapter dbt --root "$project" --format json
"$agov" check --adapter dbt --root "$project"
```

Expect exit 0, one node and health score 62. The default profile gates on
error findings. A low score alone does not fail the check. A missing or
malformed manifest gives exit 3 with structured diagnostics on stderr.
No command runs `dbt parse`.

On Windows set `$env:AGOV_ADAPTER_DBT` to the absolute path of
`agov-adapter-dbt.exe`. For any adapter, use its lowercase ID with
`--adapter` or the config field `adapter`. The environment variable uses
uppercase and replaces hyphens with underscores. Only register trusted
executables. A project can select a registered adapter, which runs with
your permissions and environment. The CLI never searches PATH or takes
an executable path from the project. A broken registration fails the request.

For an existing project, the following `agov.config.json` next to the
`analytics` directory selects a custom artifact and profile. Run
`"$agov" check --config agov.config.json --format json` from that directory.

```json
{
  "adapter": "dbt",
  "root": "./analytics",
  "profile": "./policy.yml",
  "adapterOptions": {
    "dbt": { "paths": { "manifestPath": "./artifacts/manifest.json" }, "validationMode": "strict" }
  },
  "extensionOptions": { "dbt": { "createdAt": "2026-01-01T00:00:00Z" } }
}
```

Set `policy.yml` to `name: analytics` to override just the profile name.
Native dbt accepts partial JSON or YAML profiles over its default profile.
Explicit rules replace their defaults. Standalone `profile validate` still
checks a complete JSON profile. Keep Core policy out of adapter and
extension options. Use `strict` or `lenient` for validation. Both require
a valid project file and manifest. Explicit artifact paths resolve beside
the config. The adapter otherwise reads `dbt_project.yml` and
`target/manifest.json` under the project root.

Each integration call has a 30-second timeout and a 64 MiB response limit.
Cancellation, timeout or excessive output stops the worker and exits 3.
The [Python dbt host](https://github.com/anarchitects/anarchitecture-governance/tree/main/packages/governance/host-dbt)
can use the same registered adapter independently of the CLI.

For rollback, unset `AGOV_ADAPTER_DBT` and restore your previous npm
adapter, extension and wrapper configuration. Use the npm CLI directly
or the host below. The short ID `dbt` selects the registered integration.
Existing scoped npm names continue through the JavaScript host.

## Use existing JavaScript integrations

Use Node.js 22, 24 or 26 LTS on PATH and check the requirements of your
integrations. The npm host handles the entire request, including assessment.
We tested these integrations on Node.js 24.24.0 with
`@anarchitects/governance-cli` 0.6.1 and `@anarchitects/governance-core` 0.4.4.

| Integration | npm adapter                                         | npm extension                                         |
| ----------- | --------------------------------------------------- | ----------------------------------------------------- |
| TypeScript  | `@anarchitects/governance-adapter-typescript` 0.4.2 | `@anarchitects/governance-extension-typescript` 0.2.2 |
| dbt         | `@anarchitects/governance-adapter-dbt` 0.1.10       | `@anarchitects/governance-extension-dbt` 0.1.11       |

Set `AGOV_NODE_CLI` to the absolute path of the installed npm entry point
for one invocation. For example, from a trusted TypeScript project with the
npm packages installed locally and a `governance.profile.json` file, run

```sh
AGOV_NODE_CLI="$PWD/node_modules/@anarchitects/governance-cli/dist/bin/agov.js" \
  "$agov" assess --adapter @anarchitects/governance-adapter-typescript \
  --profile governance.profile.json --root . --format json
```

The same route handles `adapter`, `adapters`, `extensions`, `adapterOptions`
and `extensionOptions` in config, and `agov.adapters` or `governance.adapters`
in package.json. Specify an adapter package or module that implements the
host's `loadWorkspace` contract. We tested dbt with a wrapper to load and
normalize dbt artifacts. Keep your existing wrapper and Python runtime
handoff when migrating.

Only enable this route for trusted projects and dependencies. The npm host
receives the original arguments, current directory and environment. It
executes the configured modules with your permissions and returns its own
exit status. Without an available host, adapter or extension requests fail
explicitly. To use manual files, pass `--workspace` with a document
path, omit `--adapter` and remove any configured extensions.

## Upgrades and migration from npm

See the [CLI changelog](https://github.com/anarchitects/anarchitecture-governance/blob/main/packages/governance/cli/CHANGELOG.md)
for the 0.0.4 changes. To roll back, restore your original configuration
and 0.0.3 executable. Remove `--remediation-context` and use JSON or Markdown
output. Version 0.0.3 provides individual recommendations only.
Before 1.0, minor releases can introduce
breaking changes. Pin the version in automation and review the target
version’s release notes before upgrading.

If you use `@anarchitects/governance-cli`, run both commands on the same
inputs. Compare exit codes, diagnostics and JSON results, allowing for
timestamps and generated signal IDs. Switch the executable path in CI when
the results agree. Restore the npm path to roll back. Installing the crate
leaves `npx agov` and JavaScript imports unchanged. Keep the npm package
for in-process APIs, adapters and extensions. See
[migration and known differences](https://github.com/anarchitects/anarchitecture-governance/blob/6704351afb5fb5b8556dafe4420e7d44f38ce114/docs/agov-compatibility.md#migration-and-known-differences).

## Troubleshooting and support

If you see an unexpected version, check which `agov` is on PATH and run the
installed binary by absolute path. For a missing input, pass explicit paths
and run the corresponding validator. For a host failure, check Node on PATH
and the absolute location of the installed npm entry point.

Report defects through [GitHub issues](https://github.com/anarchitects/anarchitecture-governance/issues).
For sensitive reports follow [SECURITY.md](https://github.com/anarchitects/anarchitecture-governance/blob/main/SECURITY.md). Review
reports before sharing them as they may contain paths or project data.
The crate includes the Apache-2.0 license, attribution in `NOTICE` and
release notes in `CHANGELOG.md`.
