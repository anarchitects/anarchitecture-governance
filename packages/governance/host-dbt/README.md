# dbt-governance

Use `dbt-governance` to check a dbt project from Python or CI. The Python
host locates artifacts, optionally runs `dbt parse`, prepares configuration and
renders reports. The wheel includes the same Rust runtime that powers
`agov`. Register the separate dbt integration and supply an existing manifest
to run checks without installing `agov`, dbt, Node.js, npm, Nx or Rust.

## Install the Python host and adapter

Version 0.0.11 switches from Node.js to the native runtime by default.
Check the [PyPI release history](https://pypi.org/project/anarchitecture-dbt-governance/#history)
before upgrading. Until 0.0.11 appears there, keep your existing 0.0.10
installation. The [dbt adapter](https://crates.io/crates/anarchitects-governance-dbt/0.0.1)
is distributed separately on crates.io.

Use CPython 3.9 or later in the 3.x series. The native wheels target
Linux (glibc 2.28+), macOS and Windows on x64 and ARM64. These POSIX commands create a
virtual environment and install a matching wheel. Cargo and Rust 1.100.1
with a linker are needed to compile the adapter. If your operator supplies
one, skip the Cargo command and set the variable to its absolute path.
Where a compatible wheel is unavailable, building the Python package from
source also requires the Rust toolchain.

```sh
prefix="$(mktemp -d)"
python3 -m venv "$prefix/python"
"$prefix/python/bin/python" -m pip install --only-binary=:all: anarchitecture-dbt-governance==0.0.11
cargo install --locked --version 0.0.1 anarchitects-governance-dbt --root "$prefix"
export AGOV_ADAPTER_DBT="$prefix/bin/agov-adapter-dbt"
host="$prefix/python/bin/dbt-governance"
"$host" setup
"$host" doctor
```

Expect `Native dbt integration verified.` from `doctor`. To check a synthetic
project without a database, run the following in the same shell.

```sh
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
"$host" check --project-dir "$project" --json
"$host" report --project-dir "$project" --format markdown --report-path "$prefix/report.md"
```

Expect exit 0, one node, health score 62 and a Markdown report.
A low score alone does not fail the check. Reports can include local
paths and project evidence. Review them before sharing.

Set `AGOV_ADAPTER_DBT` to the absolute path of a trusted adapter. On
Windows use the corresponding `.exe` and the Python environment's
`Scripts` directory. The adapter runs with your permissions. Each
extraction or interpretation has a 30-second timeout and a 64 MiB response
limit. Cancellation and limit violations stop the worker and fail the check.
Native failures never invoke npm or try another runtime.

## Commands and artifact handling

- `dbt-governance setup` and `doctor` verify the binding and registered
  adapter on a temporary empty project. They accept `--config`, require no warehouse
  and perform no downloads in native mode.
- `dbt-governance init` writes a starter `governance.yml`. Use
  `--project-dir` or `--config` to select its location and `--force` to
  replace an existing file.
- `dbt-governance check` prints a summary. `--json` prints a single report
  document. `--report-path` writes JSON even when stdout is human-readable.
- `dbt-governance report` defaults to Markdown unless the configured output
  is JSON. Use `--format json` or `--format markdown` to override it.
  `--report-path` writes the selected format. Existing output files are
  replaced.

Both assessment commands use the current directory or `--project-dir`.
They reuse an existing manifest even when `--parse` is set. By default a
missing manifest fails. Only enable `--parse` or set
`host.artifactMode: use-existing-or-parse` for trusted projects where dbt
and the appropriate adapter are installed. Parsing can execute project code.
Use `--use-existing-artifacts` to prohibit parsing for an invocation.
`--profiles-dir`, `--target` and `--target-path` select dbt paths and target.

## Configuration

CLI flags take precedence over `governance.yml`, then defaults. Use
`--config` to select a different file. Relative configuration paths resolve
beside that file. An example for existing artifacts follows.

```yaml
profile:
  document:
    name: analytics
adapter:
  paths:
    projectDir: .
    manifestPath: target/manifest.json
  options:
    validationMode: strict
extension:
  options: {}
runtime:
  reportPath: target/governance-report.json
host:
  artifactMode: require-existing
  output: human
  ci:
    failOnBlockingViolations: true
```

Use `profile.path` for YAML or JSON. Inline `profile.document` overrides
matching fields recursively. Arrays replace whole arrays. The runtime
applies defaults and validates the resolved profile. Keep adapter and extension
options outside Core policy. The binding receives explicit inputs in memory.
Project `agov.config.json` files cannot reroute the check.

Additional `adapter.paths` keys include `dbtProjectPath`, `targetPath`,
`catalogPath`, `runResultsPath` and `sourcesPath`. Both `strict` and
`lenient` validation require valid project and manifest documents.
`host.artifactMode` also accepts `use-existing-only` and
`use-existing-or-parse`. Set `host.output` to `json` for automation.
`runtime.cacheDir` applies only to the legacy Node host.

## Reports and exit codes

| Exit | Meaning                                                                       |
| ---- | ----------------------------------------------------------------------------- |
| 0    | Completed without a blocking finding, or blocking disabled by policy          |
| 1    | Blocking violations                                                           |
| 2    | Invocation, missing input, setup, parsing, malformed output or report failure |
| 3    | Incompatible runtime, adapter protocol or runtime metadata                    |

The shared runtime checks the adapter’s exit status and the
`agov.integration/1` response. Python validates the binding result.
The host report retains the `1.0.0` handoff shape with `host`, `diagnostics`,
`result`, and available `artifacts` and `runtime` metadata. Runtime identity
now names `anarchitects-governance-runtime`. The report retains the request ID,
invocation ID, host metadata, timestamp and working directory for completed
assessments and manifest extraction errors. Node-specific package names and
provider registration counts are absent. A completed check with violations has
`result.ok: true`. Inspect `result.assessment.violations` and `host.exitCode`.
Setting `host.ci.failOnBlockingViolations` to `false` preserves the findings
and changes only the blocking exit. Setup or execution failures still fail.

## Migration and rollback

Compare both installations on the same artifacts and profile, including
scores, diagnostics, violations and exit codes. Generated timestamps and
graph signal IDs may vary. Keep separate report paths while comparing.

To roll back to the published pair, run your previous Python 0.0.10
executable with its pinned npm runtime 0.1.8. Use a real installation
directory for the pinned runtime. The legacy executable can return empty
output through a symlink. For an existing Community
source installation with the pinned 0.1.9 runtime cache, version 0.0.11
also supports explicit legacy mode using Node.js 20–24.

```sh
DBT_GOVERNANCE_RUNTIME=node "$host" doctor
DBT_GOVERNANCE_RUNTIME=node "$host" check --project-dir "$project" --json
```

Only legacy `setup` may install the source pin through the package manager.
Use it only where that exact version is available. Unset
`DBT_GOVERNANCE_RUNTIME` to return to the native path.

## Optional dbt companion

The [Community companion](https://github.com/anarchitects/anarchitecture-community/tree/governance-dbt-package%400.0.3/packages/governance/dbt-package)
provides separately installed dbt macros and tests. Preserve your existing
pin when migrating. Preview a Git dependency with
`dbt-governance companion install --print --revision governance-dbt-package@0.0.3`.
Use `--write` to update `packages.yml` and `--run-dbt-deps` only when you
intend to install dependencies. `--git`, `--subdirectory` and
`--packages-file` override the defaults.

## Troubleshooting and support

If `doctor` fails, check that the registered file exists, is executable
and supports `agov.integration/1`. If a check reports a missing manifest,
verify the project and target directories or pass an existing artifact.
For a protocol mismatch, restore the previous compatible adapter or host.

See the [Python changelog](https://github.com/anarchitects/anarchitecture-governance/blob/main/packages/governance/host-dbt/CHANGELOG.md)
and the [original Community host](https://github.com/anarchitects/anarchitecture-community/tree/1e2e29ba7e5283fff1a0ceb30391b436e1075d93/packages/governance/host-dbt).
See LICENSE and NOTICE for Apache-2.0 terms and attribution. Report
issues in [Governance](https://github.com/anarchitects/anarchitecture-governance/issues)
and follow the [security policy](https://github.com/anarchitects/anarchitecture-governance/blob/main/SECURITY.md)
for sensitive reports.
