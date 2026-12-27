//! Exercise the installed command boundary with no Node or workspace tooling on PATH.
use serde_json::{Value, json};
use std::{
    env, fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

struct Case(PathBuf);
impl Case {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = env::temp_dir().join(format!(
            "agov-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        let case = Self(path);
        case.write("governance.profile.json", profile(true));
        case.write("governance.workspace.json",json!({
            "schemaVersion":1,"workspace":{"name":"shop"},
            "nodes":[
                {"id":"stock","name":"Stock","classification":{"domain":"inventory","layer":"model"}},
                {"id":"cart","classification":{"domain":"sales","layer":"model"}}
            ],
            "relations":[{"sourceNodeId":"cart","targetNodeId":"stock","kind":"dependency",
                "metadata":{"dependencyType":"static","sourceFile":"cart.rs"}}]
        }));
        case
    }
    fn write(&self, file: &str, doc: Value) {
        fs::write(self.0.join(file), doc.to_string()).unwrap();
    }
    fn command(&self, args: &[&str]) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_agov"));
        cmd.current_dir(&self.0)
            .env_remove("AGOV_NODE_CLI")
            .env("PATH", self.0.join("empty"))
            .args(args);
        cmd
    }
    fn run(&self, args: &[&str], exit: i32) -> Output {
        let result = self.command(args).output().unwrap();
        assert_eq!(result.status.code(), Some(exit), "{args:?} {result:?}");
        result
    }
    fn json(&self, args: &[&str], exit: i32) -> Value {
        let result = self.run(&[args, &["--format", "json"]].concat(), exit);
        assert!(result.stderr.is_empty(), "{result:?}");
        serde_json::from_slice(&result.stdout).unwrap()
    }
    fn error(&self, args: &[&str], exit: i32) -> Value {
        let result = self.run(args, exit);
        assert!(result.stdout.is_empty(), "{result:?}");
        serde_json::from_slice::<Value>(&result.stderr).unwrap()["error"].take()
    }
}
impl Drop for Case {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn profile(allow: bool) -> Value {
    json!({"name":"review","layers":["model"],"ownership":{"required":false},
        "allowedDomainDependencies":{"sales":if allow{vec!["inventory"]}else{vec![]},"inventory":[],"*":[]},
        "health":{"statusThresholds":{"goodMinScore":85,"warningMinScore":70}},
        "metrics":{"domain-integrity":1,"ownership-coverage":1,"documentation-completeness":1}})
}

fn environment(case: &Case) -> Value {
    fs::create_dir(case.0.join("inputs")).unwrap();
    case.write(
        "inputs/code.json",
        json!({
            "id":"code","nodes":[{"id":"core","kind":"project"}],"relations":[]
        }),
    );
    case.write(
        "inputs/ci.json",
        json!({
            "workspaceId":"ci","nodes":[{"id":"run-42","evidence":[
                {"id":"result","type":"test-report","metadata":{"conclusion":"failure"}}
            ]}],"relations":[],"capabilities":[{"id":"tests","version":"1"}]
        }),
    );
    json!({
        "version":1,"id":"migration","asOf":"2026-01-02T00:00:00Z",
        "sources":[
            {"sourceId":"nx","revision":"commit-7","authority":"discovered","path":"code.json"},
            {"sourceId":"actions","revision":"run-42","authority":"discovered","path":"ci.json"}
        ],
        "profiles":{"code":{
            "name":"project-ownership","layers":[],"allowedDomainDependencies":{},
            "ownership":{"required":true},"metrics":{},
            "health":{"statusThresholds":{"goodMinScore":85,"warningMinScore":70}}
        }},
        "links":[{"id":"validation","kind":"tested-by","sourceId":"actions",
            "authority":"discovered","revision":"run-42",
            "from":{"workspaceId":"code","nodeId":"core"},"to":{"workspaceId":"ci","nodeId":"run-42"}
        }],
        "requirements":[{"id":"tests","reference":{"workspaceId":"ci","nodeId":"run-42"},
            "capabilityId":"tests","version":"1","evidenceId":"result"}]
    })
}

const COMPOSED: &[&str] = &["assess", "--environment", "inputs/env.json"];

#[test]
fn composition_is_explicit_stable_and_separates_policy_from_coverage() {
    let case = Case::new();
    let mut manifest = environment(&case);
    // Neither the discovered profile nor a configured integration can join the request.
    case.write("agov.config.json", json!({"adapter":"missing"}));
    case.write("inputs/env.json", manifest.clone());
    let output = case.run(COMPOSED, 0);
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["status"], "covered");
    assert_eq!(report["success"], true);
    assert_eq!(report["environment"]["links"], manifest["links"]);
    assert_eq!(
        report["environment"]["inventories"][1]["revision"],
        "commit-7"
    );
    assert_eq!(report["assessments"].as_array().unwrap().len(), 1);
    let local = &report["assessments"][0];
    assert_eq!(local["workspaceId"], "code");
    assert_eq!(local["assessment"]["profile"], "project-ownership");
    assert!(
        local["assessment"]["violations"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v["subjectId"] == "core" && v["ruleId"] == "ownership-presence")
    );
    manifest["sources"].as_array_mut().unwrap().reverse();
    case.write("inputs/env.json", manifest.clone());
    assert_eq!(case.run(COMPOSED, 0).stdout, output.stdout);

    manifest["requirements"][0]["evidenceId"] = json!("absent");
    case.write("inputs/env.json", manifest.clone());
    let incomplete = case.json(COMPOSED, 0);
    assert_eq!(incomplete["status"], "unverified");
    assert_eq!(
        incomplete["coverage"][0]["gaps"],
        json!(["missing-evidence"])
    );
    assert_eq!(incomplete["assessments"], report["assessments"]);

    manifest["requirements"][0]["evidenceId"] = json!("result");
    manifest["profiles"]["code"]["rules"] = json!({"ownership-presence":{"severity":"error"}});
    case.write("inputs/env.json", manifest.clone());
    let failed = case.json(COMPOSED, 1);
    assert_eq!(failed["status"], "covered");
    assert_eq!(failed["success"], false);

    manifest["links"][0]["to"]["nodeId"] = json!("absent");
    case.write("inputs/env.json", manifest);
    let invalid = case.json(COMPOSED, 2);
    assert_eq!(invalid["status"], "invalid");
    assert_eq!(invalid["diagnostics"][0]["at"]["linkId"], "validation");
    assert!(invalid.get("assessments").is_none());
}

#[test]
fn composition_rejects_mixed_inputs_unmatched_profiles_and_broken_sources() {
    let case = Case::new();
    let mut manifest = environment(&case);
    for option in [
        "--environment",
        "--adapter",
        "--workspace",
        "--profile",
        "--config",
        "--root",
        "--format",
    ] {
        let error = case.error(&[COMPOSED, &[option, "other"]].concat(), 2);
        assert_eq!(error["code"], "agov.cli.invalid_config");
    }
    assert_eq!(
        case.error(&[COMPOSED, &["--include-top-signals"]].concat(), 2)["code"],
        "agov.cli.invalid_config"
    );
    assert_eq!(
        case.error(COMPOSED, 3)["code"],
        "agov.cli.environment_load_failed"
    );
    manifest["profiles"]["nx"] = profile(true);
    case.write("inputs/env.json", manifest.clone());
    assert_eq!(case.error(COMPOSED, 2)["code"], "agov.cli.invalid_config");
    manifest["profiles"] = json!({"code":null});
    case.write("inputs/env.json", manifest.clone());
    let error = case.error(COMPOSED, 3);
    assert_eq!(error["code"], "agov.cli.invalid_profile");
    assert_eq!(error["details"]["workspaceId"], "code");
    manifest.as_object_mut().unwrap().remove("profiles");
    case.write("inputs/env.json", manifest.clone());
    assert_eq!(case.json(COMPOSED, 0)["assessments"], json!([]));
    manifest["sources"][1]["path"] = json!("absent.json");
    case.write("inputs/env.json", manifest);
    let error = case.error(COMPOSED, 3);
    assert_eq!(error["code"], "agov.cli.workspace_load_failed");
    assert_eq!(error["details"]["sourceId"], "actions");
}

#[test]
fn policy_errors_gate_both_commands_but_warnings_and_queries_do_not() {
    let case = Case::new();
    for cmd in ["check", "assess"] {
        let report = case.json(&[cmd], 0);
        assert_eq!(report["command"], cmd);
        assert_eq!(report["success"], true);
        assert_eq!(report["assessment"]["violations"][0]["severity"], "warning");
        assert_eq!(
            report["graph"]["nodes"],
            report["assessment"]["workspace"]["nodes"]
        );
        assert_eq!(report["artifacts"]["extensionDiagnostics"], json!([]));
        assert!(report["assessment"].get("topSignals").is_none());
    }
    case.write("governance.profile.json", profile(false));
    for cmd in ["check", "assess"] {
        let report = case.json(&[cmd], 1);
        assert_eq!(report["success"], false);
        assert_eq!(
            report["assessment"]["violations"][0]["ruleId"],
            "domain-boundary"
        );
    }
    let report = case.json(&["assess", "--include-top-signals"], 1);
    assert!(report["assessment"]["topSignals"].is_array());
    let report = case.json(
        &["violations", "--severity", "error", "--project", "cart"],
        0,
    );
    assert_eq!(report["summary"]["total"], 1);
    assert_eq!(report["scope"]["filters"]["subject"], "cart");
    let report = case.json(&["recommendations", "--priority", "high"], 0);
    assert_eq!(report["summary"]["highestPriority"], "high");
    assert_eq!(
        report["summary"]["groupedByPriority"][0]["recommendations"][0],
        json!({
            "id":"reduce-cross-domain-dependencies","title":"Reduce cross-domain dependencies"
        })
    );
}

#[test]
fn filters_keep_incident_edges_and_full_health() {
    let case = Case::new();
    let inventory = case.json(&["inspect", "--domain", "sales", "--layer", "model"], 0);
    assert_eq!(inventory["summary"]["nodeCount"], 1);
    assert_eq!(inventory["summary"]["relationCount"], 1);
    let deps = case.json(
        &["dependencies", "--project", "Stock", "--type", "static"],
        0,
    );
    assert_eq!(deps["summary"]["topIncoming"][0]["nodeId"], "stock");
    assert_eq!(deps["dependencies"][0]["sourceFile"], "cart.rs");
    assert_eq!(
        case.json(&["dependencies", "--source", "stock"], 0)["nodes"],
        json!([])
    );
    let signals = case.json(&["signals", "--source", "graph"], 0);
    assert_eq!(
        signals["signalBreakdown"]["bySeverity"],
        json!([{"severity":"info","count":1}])
    );
    assert_eq!(signals["summary"]["total"], 1);
    let metrics = case.json(
        &[
            "metrics",
            "--metric",
            "Ownership Coverage",
            "--weakest",
            "1",
        ],
        0,
    );
    assert_eq!(metrics["health"]["thresholds"]["goodMinScore"], 85);
    assert_eq!(metrics["summary"]["measurementCount"], 1);
    assert_eq!(
        metrics["summary"]["weakestMetrics"][0]["id"],
        "ownership-coverage"
    );
    assert_eq!(
        metrics["health"]["score"],
        case.json(&["check"], 0)["assessment"]["health"]["score"]
    );
}

#[test]
fn explicit_config_relative_yaml_and_incomplete_evidence() {
    let case = Case::new();
    fs::create_dir(case.0.join("sub")).unwrap();
    fs::write(
        case.0.join("sub/evidence.yml"),
        r#"schemaVersion: 1
workspace:
  name: partial
  diagnostics:
    - {code: fixture.partial, message: No classification}
nodes:
  - id: unclassified
    evidence: [{source: file}]
relations: []
"#,
    )
    .unwrap();
    case.write(
        "sub/config.json",
        json!({"workspace":"evidence.yml","profile":"../governance.profile.json","format":"json"}),
    );
    let output = case.run(&["assess", "--config", "sub/config.json"], 0);
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        report["artifacts"]["diagnostics"][0]["code"],
        "fixture.partial"
    );
    assert_eq!(
        report["artifacts"]["capabilities"][0]["data"]["format"],
        "yaml"
    );
    let node = &report["graph"]["nodes"][0];
    assert_eq!(node["kind"], "unknown");
    assert_eq!(node["evidence"][0]["source"], "file");
    assert!(node.get("classification").is_none() && node.get("ownership").is_none());
    let explicit = case.json(
        &[
            "inspect",
            "--config",
            "sub/config.json",
            "--workspace",
            "governance.workspace.json",
        ],
        0,
    );
    assert_eq!(explicit["workspace"]["id"], "shop");
}

#[test]
fn validation_distinguishes_schema_errors_loader_diagnostics_and_runtime_errors() {
    let case = Case::new();
    assert_eq!(
        case.json(&["profile", "validate"], 0)["summary"]["profileName"],
        "review"
    );
    assert_eq!(
        case.json(&["workspace", "validate"], 0)["summary"]["nodeCount"],
        2
    );
    let missing = case.json(&["workspace", "validate", "--workspace", "absent.json"], 2);
    assert_eq!(
        missing["diagnostics"][0]["code"],
        "governance.workspace_loader.read_failed"
    );
    case.write(
        "governance.workspace.json",
        json!({"schemaVersion":1,"workspace":{"name":"bad"},
        "nodes":[{"id":"x"},{"id":"x"}],"relations":[{"sourceNodeId":"x","targetNodeId":"z"}]}),
    );
    let invalid = case.json(&["workspace", "validate"], 2);
    assert_eq!(
        invalid["errors"][0]["code"],
        "governance.workspace_schema.duplicate_node_id"
    );
    assert_eq!(invalid["errors"][1]["path"], "/relations/0/targetNodeId");
    let error = case.error(&["check"], 3);
    assert_eq!(error["code"], "agov.cli.invalid_workspace");
    assert_eq!(error["details"]["issues"], invalid["errors"]);
    let mut bad = profile(true);
    bad["layers"] = json!(["model", "model"]);
    bad["rules"] = json!({"org/a~b":{"severity":"fatal"}});
    bad["health"]["statusThresholds"]["warningMinScore"] = json!(99);
    case.write("governance.profile.json", bad);
    let invalid = case.json(&["profile", "validate"], 2);
    assert_eq!(invalid["summary"]["errorCount"], 3);
    assert_eq!(invalid["errors"][1]["path"], "/rules/org~1a~0b/severity");
    assert_eq!(
        case.error(&["assess"], 3)["code"],
        "agov.cli.invalid_profile"
    );
    fs::write(case.0.join("governance.profile.json"), "{").unwrap();
    assert_eq!(
        case.error(&["profile", "validate"], 2)["code"],
        "agov.cli.invalid_config"
    );
    assert_eq!(
        case.error(&["check"], 3)["code"],
        "agov.cli.profile_load_failed"
    );
}

#[test]
fn host_is_opt_in_and_never_silently_skips_extensions() {
    let case = Case::new();
    assert_eq!(
        case.error(&["inspect", "--adapter", "demo"], 3)["code"],
        "agov.cli.adapter_not_found"
    );
    case.write("agov.config.json", json!({"extensions":["demo"]}));
    assert_eq!(
        case.error(&["check"], 3)["code"],
        "agov.cli.adapter_not_found"
    );
    // On Windows a missing executable can fall through to the parent PATH.
    // Make the first candidate unusable even on a runner with Node installed.
    #[cfg(windows)]
    {
        fs::create_dir(case.0.join("empty")).unwrap();
        fs::write(case.0.join("empty/node.exe"), b"invalid executable").unwrap();
    }
    let output = case
        .command(&["check"])
        .env("AGOV_NODE_CLI", case.0.join("agov.config.json"))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(3));
    assert_eq!(
        serde_json::from_slice::<Value>(&output.stderr).unwrap()["error"]["code"],
        "agov.cli.host_unavailable"
    );
    assert_eq!(case.json(&["profile", "validate"], 0)["success"], true);
    case.write(
        "agov.config.json",
        json!({"adapters":["demo"],"workspace":"governance.workspace.json"}),
    );
    assert_eq!(
        case.error(&["inspect"], 2)["code"],
        "agov.cli.invalid_config"
    );
}

#[test]
fn help_formats_files_and_argument_errors() {
    let case = Case::new();
    assert!(
        String::from_utf8(case.run(&["--help"], 0).stdout)
            .unwrap()
            .contains("profile validate")
    );
    assert_eq!(
        case.run(&["--version"], 0).stdout,
        format!("{}\n", env!("CARGO_PKG_VERSION")).as_bytes()
    );
    assert_eq!(
        case.error(&["assess", "--task"], 2)["code"],
        "agov.cli.unknown_option"
    );
    assert_eq!(
        case.error(&["metrics", "--weakest", "-1"], 2)["code"],
        "agov.cli.missing_option_value"
    );
    assert_eq!(
        case.error(&["inspect", "--format", "yaml"], 2)["code"],
        "agov.cli.unsupported_format"
    );
    assert_eq!(
        case.error(&["inspect", "--output", "missing/report"], 2)["code"],
        "agov.cli.output_write_failed"
    );
    for format in ["table", "text", "markdown"] {
        let result = case.run(&["assess", "--format", format, "--output", "report"], 0);
        assert!(result.stdout.is_empty());
        let report = fs::read_to_string(case.0.join("report")).unwrap();
        assert!(report.contains("Top Issues") && report.contains("Measurements"));
        assert_eq!(report.starts_with("# agov assess"), format == "markdown");
    }
}

#[test]
#[cfg(unix)]
fn compatibility_process_receives_original_arguments_and_owns_exit_status() {
    use std::os::unix::fs::PermissionsExt;
    let case = Case::new();
    let node = case.0.join("node");
    fs::write(
        &node,
        "#!/bin/sh\nprintf '%s\\n' \"$@\"\nprintf 'diagnostic' >&2\nexit 1\n",
    )
    .unwrap();
    fs::set_permissions(&node, fs::Permissions::from_mode(0o700)).unwrap();
    let script = case.0.join("host with spaces.js");
    fs::write(&script, "").unwrap();
    case.write("package.json", json!({"agov":{"adapters":["demo"]}}));
    let args = ["assess", "--format", "json", "--output", "a path; $HOME"];
    let result = case
        .command(&args)
        .env("PATH", &case.0)
        .env("AGOV_NODE_CLI", &script)
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(1));
    assert_eq!(result.stderr, b"diagnostic");
    assert_eq!(
        String::from_utf8(result.stdout).unwrap(),
        format!("{}\n{}\n", script.display(), args.join("\n"))
    );
}

#[test]
fn rejects_legacy_inputs_invalid_options_and_unknown_layers() {
    let case = Case::new();
    let mut invalid = profile(true);
    invalid["nodeOverrides"] = json!({});
    invalid["allowedLayerDependencies"] = json!({"model":["infra"]});
    case.write("governance.profile.json", invalid);
    let diagnostics = case.json(&["profile", "validate"], 2);
    assert_eq!(
        diagnostics["errors"][0]["code"],
        "governance.profile.unsupported_nx_runtime_profile"
    );
    assert_eq!(
        diagnostics["errors"][2]["path"],
        "/allowedLayerDependencies/model/0"
    );
    case.write(
        "governance.workspace.json",
        json!({"schemaVersion":2,"workspace":{"name":"bad"},"projects":[],"dependencies":[]}),
    );
    let diagnostics = case.json(&["workspace", "validate"], 2);
    assert!(
        diagnostics["errors"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["code"] == "governance.workspace_schema.unsupported_legacy_field")
    );
    case.write(
        "governance.config.json",
        json!({"adapterOptions":{"abc":2}}),
    );
    assert_eq!(
        case.error(&["inspect"], 2)["code"],
        "agov.cli.invalid_config"
    );
}

#[test]
fn repository_cannot_register_a_process_or_override_its_path() {
    let case = Case::new();
    case.write(
        "agov.config.json",
        json!({"adapter":"sample",
        "adapterOptions":{"sample":{"executable":"./sample"}}}),
    );
    for (registration, exit, code) in [
        (None, 3, "agov.cli.adapter_not_found"),
        (Some(PathBuf::from("sample")), 2, "agov.cli.invalid_config"),
        (
            Some(case.0.join("missing")),
            3,
            "agov.cli.adapter_not_found",
        ),
    ] {
        let mut cmd = case.command(&["check"]);
        cmd.env_remove("AGOV_ADAPTER_SAMPLE");
        if let Some(path) = registration {
            cmd.env("AGOV_ADAPTER_SAMPLE", path);
        }
        let result = cmd.output().unwrap();
        assert_eq!(result.status.code(), Some(exit));
        assert!(result.stdout.is_empty());
        assert_eq!(
            serde_json::from_slice::<Value>(&result.stderr).unwrap()["error"]["code"],
            code
        );
    }
    fs::remove_file(case.0.join("governance.profile.json")).unwrap();
    assert_eq!(
        case.error(&["profile", "validate"], 2)["code"],
        "agov.cli.missing_profile"
    );
}

#[cfg(unix)]
#[test]
fn independent_adapter_supplies_evidence_and_cannot_override_the_gate() {
    use std::os::unix::fs::PermissionsExt;
    let case = Case::new();
    let script = case.0.join("independent integration");
    let run = |body: &str| {
        // Drain stdin to EOF, then produce exactly the configured response.
        fs::write(
            &script,
            format!("#!/bin/sh\nIFS= read -r request\n{body}\n"),
        )
        .unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
        case.command(&["check", "--adapter", "sample-plugin", "--format", "json"])
            .env("AGOV_ADAPTER_SAMPLE_PLUGIN", &script)
            .output()
            .unwrap()
    };
    let extraction = json!({"protocol":"agov.integration/1","operation":"extract","adapter":"sample-plugin",
        "result":{"adapterResult":{"workspaceName":"demo","nodes":[{"id":"one"}],"relations":[],"diagnostics":[]}}});
    let mut interpretation = json!({"protocol":"agov.integration/1","operation":"interpret","adapter":"sample-plugin",
        "result":{"classifications":{"one":{"domain":"sales"}},"capabilities":[],"signals":[],
            "violations":[{"id":"blocked","severity":"error","message":"Blocked"}],
            "diagnostics":[],"recommendations":[],"measurements":[],"success":true}});
    let both = |result: &Value| {
        format!(
            r#"case "$request" in
      *'"operation":"extract"'*) echo '{extraction}' ;;
      *'"operation":"interpret"'*) echo '{result}' ;;
      *) exit 9 ;;
    esac"#
        )
    };
    let response = run(&both(&interpretation));
    assert_eq!(response.status.code(), Some(1), "{response:?}");
    assert!(response.stderr.is_empty());
    let report: Value = serde_json::from_slice(&response.stdout).unwrap();
    assert_eq!(report["success"], false);
    assert_eq!(
        report["graph"]["nodes"][0]["classification"]["domain"],
        "sales"
    );
    interpretation["result"]["violations"] = Value::Null;
    for body in [
        "exit 0".into(),
        "echo malformed".into(),
        "echo '{} {}'".into(),
        format!("echo '{extraction}'").replace("integration/1", "integration/2"),
        format!("echo '{extraction}'").replace("sample-plugin", "wrong"),
        format!("echo '{extraction}'").replace("extract", "interpret"),
        both(&interpretation),
    ] {
        let output = run(&body);
        assert!(output.stdout.is_empty());
        assert_eq!(output.status.code(), Some(3));
        assert_eq!(
            serde_json::from_slice::<Value>(&output.stderr).unwrap()["error"]["code"],
            "agov.cli.invalid_adapter_response"
        );
    }
    let crash = run("echo noise >&2; exit 1");
    assert_eq!(crash.status.code(), Some(3));
    assert_eq!(
        serde_json::from_slice::<Value>(&crash.stderr).unwrap()["error"]["code"],
        "agov.cli.adapter_failed"
    );
}

#[path = "commands/architecture.rs"]
mod architecture;
