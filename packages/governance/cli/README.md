# agov

Use `agov` to inspect dependencies and check a workspace against a governance
profile locally or in CI. The `anarchitects-governance-cli` crate installs a single
executable that embeds `anarchitects-governance-core` 0.0.1. You only need
Node.js for [JavaScript integrations](#use-existing-javascript-integrations).

## Install agov 0.0.1

Use Rust 1.100.1, Cargo and a system linker. The native CLI targets Linux
(glibc), macOS and Windows on x64 and ARM64. These POSIX shell commands use
a fresh directory so you can keep an existing npm installation.

**Before publication**, run the example from the
[Governance repository](https://github.com/anarchitects/anarchitecture-governance)
root and replace the `cargo install` line with
`cargo install --locked --path packages/governance/cli --root "$prefix"`.
Use the registry command below once 0.0.1 is available on crates.io.

```sh
prefix="$(mktemp -d)"
cargo install --locked --version 0.0.1 anarchitects-governance-cli --root "$prefix"
agov="$prefix/bin/agov"
"$agov" --version
```

Expect `0.0.1`. On Windows use a fresh directory for `--root` and run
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

## Command reference

Use `agov --help` or `agov <command> --help`. Every command accepts
`--config <path>`, `--format text|table|markdown|json` and `--output <path>`.
Text is the default. Output replaces the file and requires an existing parent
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
explicitly. To run locally without Node, pass `--workspace` with a document
path, omit `--adapter` and remove any configured extensions.

## Upgrades and migration from npm

See the
[0.0.1 release notes](https://github.com/anarchitects/anarchitecture-governance/blob/6704351afb5fb5b8556dafe4420e7d44f38ce114/packages/governance/cli/CHANGELOG.md)
for the first native version. Before 1.0, minor releases can introduce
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
