# Governance runtime

`anarchitects-governance-runtime` lets Rust hosts load a registered integration
and assess its workspace with Governance Core 0.0.1. The native CLI and
Python dbt host link this library directly. End users install their chosen
host and adapter. There is no separate runtime executable to install.

## Try the library

This is a preview of 0.0.1. The dependency below requires that version
on [crates.io](https://crates.io/). Until then, see the
[source instructions](https://github.com/anarchitects/anarchitecture-governance/blob/main/docs/dbt-migration.md#try-the-source-builds).
Use Rust 1.100.1, Cargo and a linker. No adapter is needed to validate a
manual workspace.

Run `cargo new --bin governance-demo` and `cd governance-demo`. Replace
the empty dependencies section in `Cargo.toml` with these entries.

```toml
[dependencies]
anarchitects-governance-runtime = "=0.0.1"
serde_json = "1"
```

Replace `src/main.rs` with this example. It checks a small workspace in
memory and shows how to detect an unsupported schema version.

```rust
use anarchitects_governance_runtime::validate;
use serde_json::json;

fn main() {
    let mut doc = json!({
        "schemaVersion": 1,
        "workspace": {"name": "shop"},
        "nodes": [{"id": "orders"}],
        "relations": []
    });
    assert!(validate::workspace(&doc).is_empty());
    doc["schemaVersion"] = json!(2);
    let errors = validate::workspace(&doc);
    println!("{}", errors[0]["path"].as_str().unwrap());
}
```

Run `cargo run --quiet`. Expect `/schemaVersion`. The first validation
succeeds and the second identifies the invalid field. Validation does
not assess policy or change any files.

## Assess a registered integration

For a complete assessment, install the
[dbt adapter](https://github.com/anarchitects/anarchitecture-governance/tree/main/packages/governance/dbt)
and create its sample project. In the same shell, replace the demo program
with this host. It requires the adapter's default profile.

```rust
use anarchitects_governance_runtime::{Integration, validated_defaults};
use serde_json::json;

fn main() {
    let root = std::path::PathBuf::from(std::env::args_os().nth(1).expect("project path"));
    let adapter = Integration::resolve("dbt", &json!({}), &root, &root)
        .expect("invalid adapter configuration")
        .expect("register AGOV_ADAPTER_DBT");
    let (workspace, defaults) = adapter.load().expect("check project artifacts");
    let profile = validated_defaults(defaults).unwrap().expect("supply a profile");
    let result = adapter.assess(workspace, &profile, false).unwrap();
    println!("{}", result["assessment"]["health"]["score"]);
}
```

Run `cargo run --quiet -- "$project"` from the demo directory with the
absolute sample path. Expect a score of `62`. In production, handle
configuration and execution errors before deciding the policy exit.

## Host responsibilities

- Pass the integration ID, configuration, absolute configuration directory
  and project root to `Integration::resolve`. For `dbt`, the operator sets
  `AGOV_ADAPTER_DBT` to an absolute executable path. On Windows include
  `.exe`. Missing registration returns `Ok(None)`. A relative path or
  missing file returns an error. Only register trusted programs. They
  inherit the host's environment and permissions.
- `load` runs extraction and normalizes the workspace. Check the optional
  defaults with `validated_defaults`. For a user profile, call
  `validate::prepare_profile` and handle any validation issues before
  assessment. Explicit settings take precedence over defaults.
- `assess` runs interpretation and returns the assessment, findings,
  measurements, recommendations and diagnostics. Inspect diagnostics for
  incomplete evidence. The host decides how to present results and which
  findings fail a check.
- Each [agov.integration/1 operation](https://github.com/anarchitects/anarchitecture-governance/blob/main/docs/agov-compatibility.md#executable-integration-contract)
  uses a fresh process with a 30-second timeout and a 64 MiB response limit.
  Supply a cancellation callback with `with_cancellation`. Handle `Error`
  using its `code`, `message` and `details`. Empty or incompatible replies
  fail the operation. Check the registered executable and protocol version.

Review the [migration guide](https://github.com/anarchitects/anarchitecture-governance/blob/main/docs/dbt-migration.md)
before switching hosts. Keep the prior host and configuration for rollback.
[Report issues](https://github.com/anarchitects/anarchitecture-governance/issues)
or follow the [security policy](https://github.com/anarchitects/anarchitecture-governance/blob/main/SECURITY.md).
See the included CHANGELOG.md for version 0.0.1. Distributed under
Apache-2.0 with LICENSE and NOTICE.
