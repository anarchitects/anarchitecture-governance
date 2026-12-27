use anarchitects_governance_core::{
    assessment::{assess_policy, assessment_signals, assessment_workspace, finish_assessment},
    metrics::calculate_metrics,
    signals::merge_signals,
};
use anarchitects_governance_dbt::{
    CONTRACT_VERSION, Contributions, EXTENSION_ID, extract, interpret, validate_expansion,
};
use serde_json::{Value, json};
use std::path::Path;

// Same profile as Community governance-runtime-dbt 0.1.8. Hosts own defaults.
fn profile() -> Value {
    json!({
        "name":"dbt","layers":["staging","intermediate","marts"],"allowedDomainDependencies":{},
        "rules":{"layer-boundary":{"enabled":false},"ownership-presence":{"enabled":false},
            "documentation-gap":{"enabled":false}},
        "ownership":{"required":true},"metrics":{},
        "health":{"statusThresholds":{"goodMinScore":85,"warningMinScore":70}}
    })
}

fn workspace(name: &str) -> Value {
    let base = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    let adapter = extract(
        &base,
        &json!({"paths":{"projectDir":".","manifestPath":"manifest.json"}}),
    )
    .unwrap();
    assessment_workspace(&json!({"workspaceAdapterResult":adapter})).unwrap()
}

fn run(name: &str) -> Contributions {
    interpret(&workspace(name), &profile(), &json!({})).unwrap()
}

fn metric<'a>(c: &'a Contributions, id: &str) -> &'a Value {
    c.measurements.iter().find(|m| m["id"] == id).unwrap()
}

#[test]
fn adapter_findings_feed_the_public_core_assessment_stages() {
    for (name, score, status, diagnostics, signals, recommendations) in [
        ("simple-project", 62, "critical", 4, 3, 3),
        ("metadata-rich", 76, "warning", 7, 11, 4),
        ("layered-project", 45, "critical", 29, 34, 25),
        ("unresolved-dependency", 62, "critical", 4, 3, 3),
    ] {
        let c = run(name);
        assert_eq!(c.diagnostics.len(), diagnostics, "{name}");
        assert_eq!(c.signals.len(), signals, "{name}");
        assert_eq!(c.recommendations.len(), recommendations, "{name}");
        assert_eq!(c.measurements.len(), 11);
        assert!(
            c.signals
                .iter()
                .chain(&c.violations)
                .chain(&c.measurements)
                .all(|v| v["sourcePluginId"] == EXTENSION_ID)
        );
        let input = json!({"profile":profile()});
        let app = assess_policy(&input, &c.workspace).unwrap();
        let mut findings = app["activePolicyViolations"].as_array().unwrap().clone();
        findings.extend(c.violations);
        let built_in = assessment_signals(&input, &c.workspace, &app).unwrap();
        let combined = merge_signals(built_in.into_iter().chain(c.signals));
        let mut measurements = calculate_metrics(&c.workspace, &combined, &input["profile"]);
        measurements.extend(c.measurements);
        let report = finish_assessment(
            &input,
            &c.workspace,
            &app,
            &findings,
            &combined,
            &measurements,
        );
        assert_eq!(report["health"]["score"], score, "{name}");
        assert_eq!(report["health"]["status"], status, "{name}");
    }
}

#[test]
fn layered_findings_retain_community_ids_severity_and_supporting_evidence() {
    let c = run("layered-project");
    assert_eq!(c.violations.len(), 1);
    let v = &c.violations[0];
    assert_eq!(v["ruleId"], "dbt/no-disallowed-layer-dependency");
    assert_eq!(v["id"], "dbt-violation-d912f9e4590d0657");
    assert_eq!(v["severity"], "error");
    assert_eq!(v["reference"]["relationId"], v["subjectId"]);
    assert_eq!(
        v["details"]["supportingSignalIds"],
        json!(["dbt-signal-07d0b0604890894f"])
    );
    let fix = c
        .recommendations
        .iter()
        .find(|r| r["metadata"]["code"] == "FIX_LAYER_DEPENDENCY")
        .unwrap();
    assert_eq!(fix["id"], "dbt-recommendation-c55188698676db21");
    assert_eq!(fix["priority"], "high");
    assert_eq!(fix["signalIds"], json!(["dbt-signal-267700ef7b161c1e"]));
    assert_eq!(fix["metadata"]["triggerViolationIds"], json!([v["id"]]));
    assert_eq!(metric(&c, "dbt-layer-violation-count")["score"], 75);
    assert_eq!(metric(&c, "dbt-hotspot-count")["value"], 1);
    assert_eq!(metric(&c, "dbt-dependency-count")["value"], 4);
}

#[test]
fn normalized_metadata_and_partial_lineage_keep_distinct_diagnostics() {
    let c = run("metadata-rich");
    for id in [
        "dbt-ownership-completeness-ratio",
        "dbt-documentation-coverage-ratio",
        "dbt-test-coverage-ratio",
        "dbt-contract-adoption-ratio",
    ] {
        assert_eq!(metric(&c, id)["value"], 0.5);
    }
    assert!(
        c.signals
            .iter()
            .any(|s| s["id"] == "dbt-signal-7c204d025d7f7ed1"
                && s["metadata"]["sourceOwner"] == "finance-platform")
    );
    assert!(
        c.diagnostics
            .iter()
            .any(|d| d["id"] == "DBT_GOVERNANCE_PROFILE_INVALID:model.metadata_rich.orders:layer")
    );
    let c = run("unresolved-dependency");
    assert!(
        c.workspace["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["code"] == "governance.dbt_adapter.unresolved_dependency_target")
    );
    assert_eq!(
        c.diagnostics[3]["details"]["missingMetadata"],
        json!(["layer", "domain", "owner"])
    );
    assert_eq!(metric(&c, "dbt-dependency-count")["value"], 0);
    assert!(c.violations.is_empty());
}

#[test]
fn invalid_carriers_are_reported_together_without_using_legacy_fallback() {
    assert_eq!(EXTENSION_ID, "governance-extension:dbt");
    assert_eq!(CONTRACT_VERSION, "1");
    assert_eq!(
        validate_expansion(&Value::Null)[0]["code"],
        "dbt.expansion.missing"
    );
    let mut w = workspace("layered-project");
    w["extensions"][EXTENSION_ID]["contractVersion"] = json!("2");
    w["nodes"][0]["extensions"][EXTENSION_ID]["data"]["resource"] = json!([]);
    w["nodes"][0]["metadata"]["dbt"] = json!({});
    w["relations"][0]["extensions"][EXTENSION_ID]["data"]["relationKind"] = json!("other");
    let errors = interpret(&w, &profile(), &json!({})).unwrap_err();
    assert_eq!(errors.len(), 3);
    assert_eq!(
        errors[0]["code"],
        "dbt.expansion.unsupported_contract_version"
    );
    assert_eq!(
        errors[1]["path"],
        format!("/nodes/0/extensions/{EXTENSION_ID}/data/resource")
    );
    assert_eq!(
        errors[2]["path"],
        format!("/relations/0/extensions/{EXTENSION_ID}/data/relationKind")
    );
    assert!(errors.iter().all(|e| e["severity"] == "error"));
    let mut swapped = workspace("simple-project");
    swapped["nodes"][0]["extensions"] = swapped["extensions"].clone();
    assert_eq!(
        interpret(&swapped, &profile(), &json!({})).unwrap_err()[0]["code"],
        "dbt.expansion.invalid_carrier"
    );
}

#[test]
fn public_contracts_require_enforcement_in_the_dbt_manifest() {
    // Reduced dbt Core 1.11.11 / DuckDB build. Both an omitted contract on
    // daily_cash and explicit opt-out on disabled produce enforced: false.
    let w = workspace("contract-enforcement");
    let rule = "dbt/public-models-require-contract";
    let mut p = profile();
    p["rules"][rule] = json!({"severity":"error"});
    let c = interpret(&w, &p, &json!({})).unwrap();
    let findings: Vec<_> = c
        .violations
        .iter()
        .filter(|v| v["ruleId"] == rule)
        .collect();
    assert_eq!(findings.len(), 2);
    for model in ["daily_cash", "disabled"] {
        let id = format!("model.contract_check.{model}");
        let finding = findings.iter().find(|v| v["subjectId"] == id).unwrap();
        assert_eq!(finding["severity"], "error");
        let signal = c
            .signals
            .iter()
            .find(|s| {
                s["nodeId"] == id && s["type"] == "dbt-contract-missing-for-public-model-candidate"
            })
            .unwrap();
        assert_eq!(
            finding["details"]["supportingSignalIds"],
            json!([signal["id"]])
        );
    }
    let enabled: Vec<_> = c
        .signals
        .iter()
        .filter(|s| s["type"] == "dbt-contract-enabled")
        .map(|s| s["nodeId"].as_str().unwrap())
        .collect();
    assert_eq!(enabled, ["model.contract_check.enabled"]);
    assert_eq!(metric(&c, "dbt-contract-adoption-ratio")["value"], 0.25);
}

#[test]
fn workspace_test_evidence_applies_to_critical_assets_without_creating_test_assets() {
    let mut w = workspace("simple-project");
    w["nodes"][0]["extensions"][EXTENSION_ID]["data"]["resource"]["meta"] = json!({"anarchitects":{"governance":{
        "criticality":"high","publicInterface":true,"domain":"finance"}}});
    let c = interpret(&w, &profile(), &json!({})).unwrap();
    assert_eq!(
        c.workspace["nodes"][0]["classification"]["domain"],
        "finance"
    );
    assert_eq!(
        c.violations
            .iter()
            .map(|v| v["ruleId"].as_str().unwrap())
            .collect::<Vec<_>>(),
        [
            "dbt/critical-models-require-owner",
            "dbt/critical-models-require-tests",
            "dbt/public-models-require-contract",
            "dbt/public-models-require-description"
        ]
    );
    let absent_contract = &c.violations[2];
    assert_eq!(absent_contract["severity"], "warning");
    assert_eq!(
        absent_contract["details"]["contractResolution"],
        "unresolved"
    );
    assert_eq!(c.recommendations.len(), 4);
    assert!(c.recommendations.iter().all(|r| r["priority"] == "high"));
    let target = w["nodes"][0]["id"].clone();
    w["extensions"][EXTENSION_ID]["data"]["testEvidence"] = json!([{
        "uniqueId":"test.demo.pk","resourceType":"test","name":"pk","packageName":"demo",
        "dependsOnNodeIds":[target],"targetNodeIds":[target]}]);
    let c = interpret(&w, &profile(), &json!({})).unwrap();
    assert_eq!(metric(&c, "dbt-test-coverage-ratio")["score"], 100.0);
    assert_eq!(c.violations.len(), 3);
    assert_eq!(c.workspace["nodes"].as_array().unwrap().len(), 1);
    w["extensions"][EXTENSION_ID]["data"]["testEvidence"][0]["targetNodeIds"] = json!([false]);
    assert_eq!(
        interpret(&w, &profile(), &json!({})).unwrap_err()[0]["code"],
        "dbt.expansion.incomplete_evidence"
    );
}

#[test]
fn legacy_metadata_respects_profile_overrides_and_approval() {
    let mut w = json!({"id":"dbt:example","nodes":[
        {"id":"model.a","kind":"dbt-model","metadata":{"dbt":{"resource":{"meta":{"domain":"finance","layer":"marts","owner":42}}}}},
        {"id":"model.b","kind":"dbt-model","metadata":{"dbt":{"resource":{"meta":{"domain":"sales","layer":"marts"}}}}},
        {"id":"other","technology":"typescript"}
    ],"relations":[{"id":"ab","sourceNodeId":"model.a","targetNodeId":"model.b","kind":"lineage"}]});
    let mut p = profile();
    p["rules"]["dbt/no-mart-to-mart-dependency"] = json!({"severity":"info"});
    let c = interpret(&w, &p, &json!({"createdAt":"2026-01-02T03:04:05+01:00"})).unwrap();
    assert_eq!(c.violations.len(), 2);
    assert_eq!(
        c.violations[0]["ruleId"],
        "dbt/cross-domain-dependencies-require-approval"
    );
    assert_eq!(c.violations[1]["ruleId"], "dbt/no-mart-to-mart-dependency");
    assert_eq!(c.violations[1]["severity"], "info");
    assert_eq!(c.signals[0]["createdAt"], "2026-01-02T02:04:05.000Z");
    assert!(
        c.diagnostics
            .iter()
            .any(|d| d["code"] == "DBT_OWNER_INVALID")
    );
    assert!(
        !c.diagnostics
            .iter()
            .any(|d| d["reference"]["nodeId"] == "other")
    );
    w["relations"][0]["metadata"] = json!({"dbt":{"lineage":{"approved":"yes"}}});
    p["rules"]["dbt/no-mart-to-mart-dependency"]["enabled"] = json!(false);
    assert!(interpret(&w, &p, &json!({})).unwrap().violations.is_empty());
}

#[test]
fn missing_native_evidence_is_distinct_from_missing_optional_metadata() {
    let mut w = workspace("layered-project");
    w["nodes"][0]["extensions"] = json!({});
    w["relations"][0]["extensions"] = json!({});
    let issues = interpret(&w, &profile(), &json!({})).unwrap_err();
    assert_eq!(issues.len(), 2);
    assert!(issues.iter().all(|e| e["code"] == "dbt.expansion.missing"));
    let mut envelope = workspace("simple-project")["extensions"][EXTENSION_ID].take();
    envelope["extensionId"] = json!("another-extension");
    envelope["data"]["technology"] = json!("other");
    envelope["data"]["projectNodeIds"] = json!([null]);
    let issues = validate_expansion(&envelope);
    assert_eq!(
        issues
            .iter()
            .map(|e| e["path"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["/extensionId", "/data/technology", "/data/projectNodeIds"]
    );
}
