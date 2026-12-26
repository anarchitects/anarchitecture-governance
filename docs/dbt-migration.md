# Migrating dbt Governance checks

Keep the current installation available while comparing the same artifacts and
policy. The native integration is available from source. The published
`agov` 0.0.1 predates the integration protocol. The published Python host
0.0.10 still uses Node.js.

## Choose a consumer path

| Current entry point                                                                               | How to migrate or keep using it                                                                                                                                                                                                                |
| ------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `anarchitecture-dbt-governance` on PyPI                                                           | Install the [candidate wheel and adapter](../packages/governance/host-dbt/README.md#install-from-a-governance-checkout) separately. Keep the `dbt-governance` command, `governance.yml` and artifact paths. The wheel embeds the Rust runtime. |
| npm `agov` with a dbt wrapper and extension                                                       | Try [native agov with the dbt adapter](../packages/governance/cli/README.md#run-an-independently-installed-adapter) in a second installation. Copy the profile first and check the rule defaults below.                                        |
| `@anarchitects/governance-cli` JS imports, callbacks or custom adapters                           | Retain the npm API and the existing module configuration. The optional [Node bridge](../packages/governance/cli/README.md#use-existing-javascript-integrations) forwards the entire CLI invocation. It does not expose callbacks to Rust.      |
| `@anarchitects/governance-adapter-dbt` 0.1.10 and `@anarchitects/governance-extension-dbt` 0.1.11 | Keep direct imports, types, normalization helpers, extension registration and provider APIs on npm. For whole checks, the independently installed `agov-adapter-dbt` handles both stages.                                                      |
| `@anarchitects/governance-runtime-dbt` 0.1.8                                                      | Keep `runDbtGovernanceRuntime`, `runDbtGovernanceRuntimeFromJson` and the JSON executable for existing callers. The native adapter speaks a two-operation protocol. It cannot consume a runtime request directly.                              |
| dbt macros, tests and docs                                                                        | Keep the [Community companion](https://github.com/anarchitects/anarchitecture-community/tree/governance-dbt-package%400.0.3/packages/governance/dbt-package) in `packages.yml`. It has its own lifecycle. Neither host bundles it.             |

Set `AGOV_ADAPTER_DBT` to an absolute, trusted executable path in the operator
environment. The adapter runs with the operator's privileges. Projects select
the ID `dbt`. Both hosts use the [same process contract](agov-compatibility.md#executable-integration-contract).
Python alone manages optional `dbt parse`. It reuses an existing manifest.

## Preserve policy when leaving the generic npm CLI

The native dbt default profile follows the published dbt runtime and Python
host. It disables three Core rules by default. The generic npm CLI enables
them by default. If your generic CLI profile relied on those defaults, merge
these entries into its existing `rules` object. Preserve any explicit severity,
options or disabled rules. Skip this change for a profile already using the
dbt runtime defaults.

```json
{
  "rules": {
    "layer-boundary": { "enabled": true },
    "ownership-presence": { "enabled": true },
    "documentation-gap": { "enabled": true }
  }
}
```

For the [valid project](https://github.com/anarchitects/anarchitecture-community/tree/1e2e29ba7e5283fff1a0ceb30391b436e1075d93/packages/governance/adapter-dbt/tests/fixtures/artifacts/valid-project)
and [standalone profile](../packages/governance/cli-js/tests/fixtures/standalone-cli/passing-profile.json),
the npm CLI 0.6.1 and native CLI both scored 59 and exited 1. Without the
explicit rules, native output omitted six documentation findings. With the
rules, all eight violations, 17 measurements, 13 adapter diagnostics, nine
nodes and five relations matched. Native output also included 26 extension
diagnostics and 16 recommendations, compared with zero and one through
the npm wrapper. Check any automation that counts or filters these fields.
Keep the JS route if it requires the original report.

## Check the result before switching

Run the old and candidate hosts against the same manifest, catalog, profile
and options in separate environments. Use separate report paths. Compare
node and relation IDs, classifications, diagnostics, rule IDs, severities,
measurements and health. Match findings by ID. Timestamps, request IDs and
generated graph signal IDs can vary.

| Outcome                             | Python check | Native agov check |
| ----------------------------------- | ------------ | ----------------- |
| Completed without blocking findings | 0            | 0                 |
| Blocking findings                   | 1 by default | 1                 |
| Missing or malformed manifest       | 2            | 3                 |
| Incompatible integration protocol   | 3            | 3                 |

Python's `host.ci.failOnBlockingViolations: false` keeps findings and changes
only the blocking exit. A host failure still fails. Read Python's
`host.exitCode` and `result.ok` together. Native agov writes structured
execution failures to stderr. Do not treat an exit code alone as an assessment.

The Python report retains the request and invocation IDs, working directory,
timestamp and host metadata for completed checks and manifest extraction
errors. Runtime identity now names `anarchitects-governance-runtime` with
`adapter: dbt` and `protocol: agov.integration/1`. The native host omits the
Node runtime ID, npm package references and JS provider registration counts.
Keep the original runtime for consumers that depend on those fields.

### Guard the old JSON executable

On macOS ARM64 with Node 24.24.0, the npm 0.1.8 executable symlink under
`node_modules/.bin` returned exit 0 and empty stdout. Resolve the real script
before invocation. The following example accepts a runtime request in
`request.json` and rejects an empty, malformed or failed response.

```sh
runtime="$(node -p "require('node:fs').realpathSync('node_modules/.bin/dbt-governance-runtime')")" &&
  node "$runtime" < request.json > response.json &&
  node -e '
    const r = JSON.parse(require("node:fs").readFileSync("response.json", "utf8"))
    if (r.ok !== true || !Array.isArray(r.assessment?.violations)) process.exit(2)
    if (r.assessment.violations.some(v => v.severity === "error")) process.exit(1)
  '
```

The example applies the default blocking policy. Direct JavaScript callers
can use the JSON API instead. Keep runtime errors and their diagnostics for
troubleshooting.

## Roll back independently

- **Python** — Run the previously installed 0.0.10 executable with its
  pinned 0.1.8 runtime. Use a real cache directory. A symlinked npm package
  tree can trigger the same empty-output problem. For an existing Community
  source pin of 0.1.9, follow the [explicit Node rollback](../packages/governance/host-dbt/README.md#migration-and-rollback).
- **CLI** — Restore the original profile and module configuration. Run the
  npm executable by its full path or set `AGOV_NODE_CLI` to its absolute
  `dist/bin/agov.js` path. Unset `AGOV_ADAPTER_DBT` for that invocation.
- **Companion** — Keep the existing Git URL, `packages/governance/dbt-package`
  subdirectory, revision and lockfile. The helper defaults to
  `governance-dbt-package@0.0.1`. Use `--revision governance-dbt-package@0.0.3`
  only for a deliberate upgrade. Restore both files before rerunning
  `dbt deps` to roll back. [Community #469](https://github.com/anarchitects/anarchitecture-community/issues/469)
  tracks dbt Hub separately.

## Release and retirement status

[Governance #58](https://github.com/anarchitects/anarchitecture-governance/issues/58)
keeps the existing consumers and publishing paths available. The runtime
and adapter crates are unpublished. The CLI needs a registry-resolvable
runtime for its next crates.io release. The Python wheel embeds the library
and requires a separately available adapter. Keep the binding private.

Verify clean installs from each authorized distribution before switching
that consumer. Preserve version and tag history. Keep one publisher for the
Python package when ownership changes. Direct JS consumers still require the
npm packages. Retirement needs a separate owner decision after migration and
rollback verification.
