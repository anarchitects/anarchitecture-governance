# dbt integration for Governance

`anarchitects-governance-dbt` provides the `agov-adapter-dbt` executable.
It reads local dbt artifacts and contributes lineage, diagnostics, findings,
measurements and recommendations to a Governance host. The host calls
Governance Core for policy evaluation and scoring. The integration
doesn't run dbt, connect to a warehouse or write to the project.

## Install and extract a model

The example installs [adapter 0.0.1](https://crates.io/crates/anarchitects-governance-dbt/0.0.1).
To test the contract enforcement correction before its release, use the
[source instructions](https://github.com/anarchitects/anarchitecture-governance/blob/main/docs/dbt-migration.md#try-the-source-builds).
Use Rust 1.100.1, Cargo and a linker. This POSIX example installs into a
temporary directory and makes a synthetic project with a single model.
It needs no database, dbt installation or host.

```sh
prefix="$(mktemp -d)"
cargo install --locked --version 0.0.1 anarchitects-governance-dbt --root "$prefix"
export AGOV_ADAPTER_DBT="$prefix/bin/agov-adapter-dbt"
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
```

Send one extraction request. Python 3 here only encodes the paths and
checks the response.

```sh
python3 - "$project" <<'PY'
import json, os, subprocess, sys
root = os.path.abspath(sys.argv[1])
request = {
    "protocol": "agov.integration/1", "adapter": "dbt", "operation": "extract",
    "input": {"root": root, "base": root, "options": {}}
}
output = subprocess.check_output(
    [os.environ["AGOV_ADAPTER_DBT"]], input=json.dumps(request).encode()
)
reply = json.loads(output)
if "error" in reply:
    raise SystemExit(reply["error"])
print(reply["result"]["adapterResult"]["nodes"][0]["id"])
PY
```

Expect `model.shop.orders`. Extraction alone produces no score. For an
assessment use a host supporting `agov.integration/1`. The published
`agov` 0.0.1 and Python host 0.0.10 predate this protocol. With a compatible
native CLI, run `agov check --adapter dbt --root "$project" --format json`.
Expect one node, health score 62 and exit 0. A missing or malformed
manifest produces diagnostics and CLI exit 3. Check diagnostics even when
the check passes. Unsupported resource types can leave gaps.

Register only a trusted absolute path. On Windows use the `.exe` file.
The adapter inherits the host's environment and permissions. The
[Python host](https://github.com/anarchitects/anarchitecture-governance/tree/main/packages/governance/host-dbt)
uses the same registration without requiring the CLI.

## Inputs and protocol

By default the host supplies the project root. Provide `dbt_project.yml`
and `target/manifest.json`. Use `adapterOptions.dbt.paths` in the CLI
configuration to override `projectDir`, `dbtProjectPath` or `manifestPath`.
Relative paths resolve from the configuration directory. The project file
and directory must agree. Both `strict` and `lenient` validation require
readable project and manifest documents.

The executable speaks [agov.integration/1](https://github.com/anarchitects/anarchitecture-governance/blob/main/docs/agov-compatibility.md#executable-integration-contract).
Each process reads one JSON request from stdin to EOF and writes one reply.
Inspect the reply for `error` even on exit 0. The `extract` operation returns
the adapter result and profile defaults. The `interpret` operation takes a
normalized workspace and profile and returns contributions. Rust callers
can use `anarchitects_governance_dbt::extract`, `validate_expansion` and
`interpret`. The dbt expansion uses contract version `1`.

## Public model contracts

`dbt/public-models-require-contract` checks whether public or governed
models enforce their schema. Declare column types and set
`contract: {enforced: true}` under the model's `config`. Rebuild the dbt
manifest before checking again.

Adapter 0.0.1 counts any contract object, including dbt's default
`enforced: false`. With the correction, a missing or disabled contract
produces a warning by default. Check the report even when the host exits
successfully. A profile that sets the rule to `error` can now block CI.
The contract-enabled signal and adoption ratio also reflect enforcement.

## Migration and support

Compare [rule defaults and report fields](https://github.com/anarchitects/anarchitecture-governance/blob/main/docs/dbt-migration.md)
before switching. Keep the existing JavaScript APIs and dbt companion
installation for callers that use them. To revert, restore the previous
host, configuration and adapter registration.

[Report an issue](https://github.com/anarchitects/anarchitecture-governance/issues)
or follow the [security policy](https://github.com/anarchitects/anarchitecture-governance/blob/main/SECURITY.md).
See the included CHANGELOG.md for version 0.0.1. Distributed under
Apache-2.0 with LICENSE and NOTICE.
