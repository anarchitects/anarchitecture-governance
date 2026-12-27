# @anarchitects/governance-cli

## Overview

`@anarchitects/governance-cli` provides the `agov` command-line interface and a
standalone Governance host API. It loads workspace data, runs Governance
assessment commands, validates inputs, renders command output, and returns
process-friendly exit codes for local and CI usage.

Use this package when you want to run Governance from a shell, CI job, or
automation script without writing a custom host.

For native execution, install [agov from crates.io](https://crates.io/crates/anarchitects-governance-cli).
Keep this npm package for existing scripts, JavaScript imports and Node.js integrations.
Neither installation replaces the other. They both provide a command called `agov`.
Use `npx agov` for the local npm command and an explicit path for the native binary.

## Key Concepts

- `agov assess` runs a Governance assessment and renders assessment artifacts.
- `agov check` runs a Governance gate suitable for CI.
- Inspection commands render focused slices such as metrics, violations,
  recommendations, signals, dependency relations, and workspace inventory.
- Validation commands check profile and workspace documents.
- Adapter mode loads a concrete Governance adapter package by name.
- Workspace document mode reads an existing workspace or adapter-result
  document from disk.

## Install and try it

Use Node.js 24 LTS and npm in a fresh project. This example targets
CLI 0.6.5, which requires `@anarchitects/governance-core@^0.4.6`.
Until 0.6.5 appears in the [npm version history](https://www.npmjs.com/package/@anarchitects/governance-cli?activeTab=versions),
use the published 0.6.1 CLI. The target channel for 0.6.5 is `next`.
An unversioned install follows `latest` (0.6.1 at release preparation).
Check `npm view @anarchitects/governance-cli dist-tags` to see which
versions the channels select. This POSIX example needs no adapter.

```sh
npm init -y
npm install --save-dev --save-exact @anarchitects/governance-cli@0.6.5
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
npx agov inspect --workspace governance.workspace.json
npx agov check --workspace governance.workspace.json --profile governance.profile.json --format json
```

Look for `cart` in the inventory and `"success": true` in the assessment.
Warnings can accompany a successful check. Exit 0 means success, 1 means a
policy failure, 2 means invalid configuration or input and 3 means a runtime
failure. Use `npx agov --help` for flags. Output goes to stdout by default.
Use a fresh path with `--output` to avoid overwriting an existing file.

## Public API

The package publishes the `agov` binary and a root TypeScript entrypoint.

The root exports these command functions.

- `runAgovAssess(...)`
- `runAgovCheck(...)`
- `runAgovInspect(...)`
- `runAgovMetrics(...)`
- `runAgovViolations(...)`
- `runAgovRecommendations(...)`
- `runAgovSignals(...)`
- `runAgovDependencies(...)`
- `runAgovProfileValidate(...)`
- `runAgovWorkspaceValidate(...)`
- `runAgovCli(...)`

The root entrypoint also exports command option/result types, parser helpers,
runtime option resolution helpers, exit-code constants, and CLI runtime error
types.

```ts
import {
  runAgovCheck,
  type AgovCheckOptions,
  type AgovCheckResult,
} from '@anarchitects/governance-cli';

const options: AgovCheckOptions = {
  workspacePath: './governance.workspace.json',
  profilePath: './governance.profile.json',
};
const result: AgovCheckResult = await runAgovCheck(options);
console.log(result.success); // true for the example above
```

Save the example as `check.mts` in the same project. Run `node check.mts`
with Node.js 24 LTS and expect `true`. For a production runtime import,
install the package as a regular dependency.

## Usage

### Assessment And Gate Commands

```bash
npx agov assess --workspace ./governance.workspace.json --profile ./governance.profile.json
npx agov check --workspace ./governance.workspace.json --profile ./governance.profile.json
npx agov assess --workspace ./governance.workspace.json --profile ./governance.profile.json --include-top-signals
```

`Top Issues` stays focused on actionable `warning` and `error` findings. Use
`agov assess --include-top-signals` when you want a separate `Top Signals`
section that can include `info`-level telemetry for architecture inspection or
debugging.

### Use a Node.js integration

Install only the adapters and extensions you trust. They execute code with
your process permissions. For example, in a TypeScript project with a profile:

```sh
npm install --save-dev @anarchitects/governance-adapter-typescript @anarchitects/governance-extension-typescript
npx agov assess --adapter @anarchitects/governance-adapter-typescript --root . --profile governance.profile.json
```

To use this host from native agov, set
`AGOV_NODE_CLI="$PWD/node_modules/@anarchitects/governance-cli/dist/bin/agov.js"`
in the native process environment. Keep Node.js on PATH. The host resolves
packages from the consumer installation. For dbt, see the
[adapter wrapper and migration examples](https://github.com/anarchitects/anarchitecture-governance/tree/main/packages/governance/cli#use-existing-javascript-integrations).

### Host Configuration Layering

The standalone CLI host keeps canonical policy separate from adapter-specific
and extension-specific runtime config.

Use the canonical Governance profile for Core-owned policy only:

- profile rules and policy
- canonical ownership requirements
- canonical domain, layer, and scope expectations

Do not put adapter extraction options or extension interpretation options into
the canonical profile.

Use `agov.config.json` or `governance.config.json` for host-owned layering:

```json
{
  "profile": "./governance.profile.json",
  "adapter": "@anarchitects/governance-adapter-typescript",
  "extensions": ["@anarchitects/governance-extension-typescript"],
  "adapterOptions": {
    "@anarchitects/governance-adapter-typescript": {
      "discoveryConfig": {
        "projects": [
          { "pattern": "libs/*", "projection": { "type": "library" } }
        ]
      }
    }
  },
  "extensionOptions": {
    "@anarchitects/governance-extension-typescript": {
      "signals": {
        "createdAt": "2026-06-12T00:00:00.000Z"
      }
    }
  }
}
```

In that layering:

- `profile` remains canonical Core policy
- `adapterOptions` routes only to adapter creation/loading
- `extensionOptions` routes only to extension creation/registration/runtime
- Core evaluation receives the resolved canonical profile and normalized
  workspace data, not the host config blobs directly

Current precedence rules:

- explicit CLI flags override host config for `profile`, `adapter`, `workspace`,
  `root`, and `format`
- host config provides `extensions`, `adapterOptions`, and `extensionOptions`
- explicit configured extensions are loaded first, then an inferred matching
  extension may be added for adapter flows if it is available and not already
  configured

TypeScript example:

- TypeScript discovery config belongs in `adapterOptions` for
  `@anarchitects/governance-adapter-typescript`
- TypeScript extension interpretation config belongs in `extensionOptions` for
  `@anarchitects/governance-extension-typescript`
- canonical policy still belongs in `governance.profile.json`

dbt-oriented note:

- future dbt hosts should apply the same ownership layering between canonical profile,
  dbt adapter config, dbt extension config, and dbt runtime/host options
- dbt-specific extraction and interpretation options should not be folded into
  the canonical profile

dbt example:

```json
{
  "profile": "./governance.profile.json",
  "adapter": "@anarchitects/governance-adapter-dbt",
  "extensions": ["@anarchitects/governance-extension-dbt"],
  "adapterOptions": {
    "@anarchitects/governance-adapter-dbt": {
      "paths": {
        "projectDir": "./analytics",
        "manifestPath": "./analytics/target/manifest.json"
      },
      "validationMode": "strict"
    }
  },
  "extensionOptions": {
    "@anarchitects/governance-extension-dbt": {
      "signals": {},
      "metrics": {}
    }
  }
}
```

### Inspection Commands

```bash
npx agov inspect --workspace ./governance.workspace.json --format table
npx agov metrics --workspace ./governance.workspace.json --profile ./governance.profile.json --format json
npx agov violations --workspace ./governance.workspace.json --profile ./governance.profile.json --severity error
npx agov recommendations --workspace ./governance.workspace.json --profile ./governance.profile.json --priority high
npx agov signals --workspace ./governance.workspace.json --profile ./governance.profile.json --source rule
npx agov dependencies --workspace ./governance.workspace.json --format json
```

## Compatibility

The CLI accepts canonical graph data through `nodes` and `relations`. The
`dependencies` command remains user-facing terminology for dependency-kind
relations, but the underlying workspace contract stays canonical.

## FAQ

### Does the CLI include a TypeScript adapter?

No. Install the adapter package separately and pass it with `--adapter`, or use
a workspace document.

### Should libraries import CLI internals?

No. Programmatic consumers should import from `@anarchitects/governance-cli` or
use `@anarchitects/governance-core` directly.

### Does `agov check` differ from `agov assess`?

Yes. `agov check` is intended for governance gate behavior and CI exit codes.
`agov assess` is intended for assessment output.

## Troubleshooting and releases

If a command behaves differently from the API, check the installed version
with `npm ls @anarchitects/governance-cli`. Invoke `./node_modules/.bin/agov`
from that project to avoid accidentally running the native executable.
For a load error, verify the workspace and profile paths and check that the
adapter and extension are installed locally. To roll back, restore the
previous manifest and lockfile and run `npm ci` in a clean checkout.

[Governance Foundation](https://github.com/anarchitects/anarchitecture-governance)
maintains this package. The [npm version history](https://www.npmjs.com/package/@anarchitects/governance-cli?activeTab=versions)
tracks published versions. Existing imports and command names are unchanged.
[Report a problem](https://github.com/anarchitects/anarchitecture-governance/issues)
with your versions and a minimal reproduction. Follow the
[security policy](https://github.com/anarchitects/anarchitecture-governance/security/policy)
for sensitive reports.

## License

Copyright © 2026 Optimalist BV and Anarchitects contributors.

Licensed under the Apache License, Version 2.0. See the repository [LICENSE](https://github.com/anarchitects/anarchitecture-governance/blob/main/LICENSE) and [NOTICE](https://github.com/anarchitects/anarchitecture-governance/blob/main/NOTICE) files.
