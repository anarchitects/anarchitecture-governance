# agov

Assess one workspace against a standalone governance profile. The native
`anarchitects-governance-cli` binary reads documents and calls Rust Governance
Core directly. You need Node.js only for the optional npm integration path.

## Install agov 0.0.1

Use Rust 1.100.1, Cargo and a system linker. The registry package is
`anarchitects-governance-cli`. It installs one executable named `agov`.
The following POSIX shell commands install it in a fresh directory so an
existing npm command stays available. Use this command once version 0.0.1
is available on crates.io.

```sh
prefix="$(mktemp -d)"
cargo install --locked --version 0.0.1 anarchitects-governance-cli --root "$prefix"
agov="$prefix/bin/agov"
"$agov" --version
```

Expect `0.0.1`. On Windows use a fresh directory for `--root` and run
`bin\agov.exe` under that directory. The native CLI targets Linux (glibc),
macOS and Windows on x64 and ARM64. The optional JavaScript bridge supports
Node.js 22, 24 and 26 LTS, subject to the requirements of your integrations.
To build before publication, substitute
`cargo install --locked --path packages/governance/cli --root "$prefix"`
from the [Governance repository](https://github.com/anarchitects/anarchitecture-governance).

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

Both validators should report `valid`. Inspection should list `cart` and the
check should exit 0 with `"success": true` in `result.json`. To see a validation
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
relative to the config file. Flags override config values.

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

Keep the npm CLI and its packages installed in a trusted environment. To
opt in for one invocation, supply the absolute path of the installed npm
entry point. For example, from a configured TypeScript project run

```sh
AGOV_NODE_CLI="$PWD/node_modules/@anarchitects/governance-cli/dist/bin/agov.js" \
  "$agov" assess --adapter @anarchitects/governance-adapter-typescript \
  --profile governance.profile.json --root . --format json
```

The same route handles `adapter`, `adapters`, `extensions`, `adapterOptions`
and `extensionOptions` in config, and `agov.adapters` or `governance.adapters`
in package.json. Specify an adapter package or supported module, not a short
technology name. Keep the existing dbt wrapper and Python runtime handoff.

Only enable this route for trusted projects and dependencies. It runs the
npm host with Node from PATH, the original arguments, current directory and
environment. The npm host loads and executes the configured modules and owns
the whole result. Without an available host, adapter or extension requests
fail explicitly. Remove adapter selection and configured extensions to run
a purely document-based assessment. Keep JS imports on the npm package.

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
