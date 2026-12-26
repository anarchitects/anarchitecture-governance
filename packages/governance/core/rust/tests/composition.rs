use anarchitects_governance_core::composition::assess_subject;
use serde_json::{Value, json};

fn fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/composed-assessment.json")).unwrap()
}

fn invalid(input: &Value, code: &str) -> Value {
    let report = assess_subject(input).unwrap();
    assert_eq!(report["status"], "invalid");
    assert!(report.get("assessments").is_none());
    assert!(report.get("coverage").is_none());
    assert_eq!(report["diagnostics"][0]["code"], code);
    report["diagnostics"][0].clone()
}

#[test]
fn selects_local_policy_and_preserves_distinct_sources() {
    let input = fixture();
    let report = assess_subject(&input).unwrap();
    let supplied = &input["environment"];
    let result = &report["environment"];
    assert_eq!(report["diagnostics"], json!([]));
    assert_eq!(report["status"], "covered");
    assert_eq!(report["coverage"].as_array().unwrap().len(), 2);
    assert_eq!(
        report["coverage"][0]["requirement"],
        supplied["requirements"][1]
    );
    assert_eq!(result["inventories"][0], supplied["inventories"][2]);
    assert_eq!(result["inventories"][2], supplied["inventories"][0]);
    assert_eq!(result["links"][1], supplied["links"][0]);
    assert_eq!(result["links"][0], supplied["links"][1]);
    assert_eq!(report["assessments"].as_array().unwrap().len(), 1);
    let local = &report["assessments"][0];
    assert_eq!(local["workspaceId"], "implementation");
    assert_eq!(
        local["assessment"]["workspace"],
        result["inventories"][1]["workspace"]
    );
    assert!(local["assessment"]["health"]["score"].is_number());
    assert!(report.get("health").is_none());
    assert!(report.get("scores").is_none());
}

#[test]
fn order_and_context_do_not_change_scoring() {
    let mut input = fixture();
    let report = assess_subject(&input).unwrap();
    for path in [
        "/inventories/1/workspace/nodes",
        "/inventories",
        "/links",
        "/requirements",
    ] {
        input["environment"]
            .pointer_mut(path)
            .unwrap()
            .as_array_mut()
            .unwrap()
            .reverse();
    }
    assert_eq!(assess_subject(&input).unwrap(), report);
    input["environment"]["links"] = json!([]);
    input["environment"]["requirements"] = json!([]);
    input["environment"]["inventories"][0]["workspace"]["nodes"] = json!([]);
    let result = assess_subject(&input).unwrap();
    assert_eq!(result["status"], "not-assessed");
    assert_eq!(result["assessments"], report["assessments"]);
    assert_eq!(result["environment"]["links"], json!([]));
}

#[test]
fn missing_evidence_and_capabilities_cannot_be_borrowed() {
    let mut input = fixture();
    let workspace = &mut input["environment"]["inventories"][2]["workspace"];
    workspace["capabilities"] = json!([]);
    workspace["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("evidence");
    let report = assess_subject(&input).unwrap();
    assert_eq!(report["status"], "unverified");
    assert_eq!(
        report["coverage"][0]["gaps"],
        json!(["missing-capability", "missing-evidence"])
    );
    assert_eq!(report["coverage"][1]["status"], "covered");
    assert_eq!(
        report["assessments"],
        assess_subject(&fixture()).unwrap()["assessments"]
    );
}

#[test]
fn checks_exact_capability_version_and_unique_typed_evidence() {
    let mut input = fixture();
    input["environment"]["requirements"][1]["version"] = json!("2");
    for (evidence, gap) in [
        (json!([{"id":"trace"}]), "invalid-evidence"),
        (
            json!([{"id":"trace","type":"a"},{"id":"trace","type":"b"}]),
            "ambiguous-evidence",
        ),
    ] {
        input["environment"]["inventories"][2]["workspace"]["nodes"][0]["evidence"] = evidence;
        let report = assess_subject(&input).unwrap();
        assert_eq!(report["coverage"][0]["status"], "unverified");
        assert_eq!(
            report["coverage"][0]["gaps"],
            json!(["version-mismatch", gap])
        );
    }
}

#[test]
fn rejects_duplicate_ids_in_each_namespace_before_scoring() {
    for (path, kind) in [
        ("/inventories", "workspace"),
        ("/inventories/1/workspace/nodes", "node"),
        ("/inventories/1/workspace/relations", "relation"),
        ("/inventories/1/workspace/capabilities", "capability"),
        ("/requirements", "requirement"),
        ("/links", "link"),
    ] {
        let mut input = fixture();
        let items = input["environment"]
            .pointer_mut(path)
            .unwrap()
            .as_array_mut()
            .unwrap();
        items.push(items[0].clone());
        assert_eq!(invalid(&input, "duplicate-id")["kind"], kind);
    }
}

#[test]
fn references_require_one_qualified_local_id_even_when_globally_unique() {
    for (reference, code) in [
        (Value::Null, "missing-reference"),
        (json!({"nodeId":"orders"}), "ambiguous-reference"),
        (json!({"relationId":"writes"}), "missing-workspace-id"),
        (
            json!({"workspaceId":"implementation","nodeId":"orders","relationId":"writes"}),
            "ambiguous-reference",
        ),
        (
            json!({"workspaceId":"other","nodeId":"orders"}),
            "unknown-workspace",
        ),
        (
            json!({"workspaceId":"intent","nodeId":"store"}),
            "unknown-node",
        ),
        (
            json!({"workspaceId":"intent","relationId":"writes"}),
            "unknown-relation",
        ),
    ] {
        let mut input = fixture();
        input["environment"]["links"][0]["from"] = reference.clone();
        let diagnostic = invalid(&input, code);
        assert_eq!(diagnostic["at"]["linkId"], "observed");
        assert_eq!(diagnostic["endpoint"], "from");
        assert_eq!(diagnostic["reference"], reference);
    }
}

#[test]
fn invalid_local_references_and_missing_ids_have_stable_diagnostics() {
    let mut input = fixture();
    let relation = &mut input["environment"]["inventories"][1]["workspace"]["relations"][0];
    relation["targetNodeId"] = json!("run");
    let diagnostic = invalid(&input, "unknown-node");
    assert_eq!(
        diagnostic["at"],
        json!({"workspaceId":"implementation","relationId":"writes"})
    );
    input["environment"]["links"][0]["id"] = json!(" ");
    input["environment"]["links"][1]["id"] = Value::Null;
    let report = assess_subject(&input).unwrap();
    assert_eq!(report["diagnostics"].as_array().unwrap().len(), 3);
    assert_eq!(report["diagnostics"][0]["code"], "missing-id");
    input["environment"]["links"]
        .as_array_mut()
        .unwrap()
        .reverse();
    assert_eq!(assess_subject(&input).unwrap(), report);
}

#[test]
fn requires_one_well_formed_subject_with_explicit_provenance_and_time() {
    for (path, value) in [
        ("/version", json!(2)),
        ("/inventories", json!([])),
        ("/links", Value::Null),
        ("/asOf", json!("2026-01-02")),
        ("/inventories/0/revision", json!("")),
        ("/inventories/1/sourceId", Value::Null),
        ("/links/0/authority", json!(42)),
    ] {
        let mut input = fixture();
        *input["environment"].pointer_mut(path).unwrap() = value;
        assert_eq!(assess_subject(&input).unwrap_err().name, "TypeError");
    }
    let mut mixed = fixture();
    mixed["workspace"] = json!({});
    assert!(assess_subject(&mixed).is_err());
}

#[test]
fn replays_existing_single_subject_requests_and_errors() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("../../tests/conformance/v1/cases.json")).unwrap();
    for case in cases
        .iter()
        .filter(|case| case["operation"] == "buildGovernanceAssessmentArtifacts")
    {
        let input = &case["args"][0];
        let result = assess_subject(input);
        if let Some(error) = case.get("error") {
            let failure = result.unwrap_err();
            assert_eq!(failure.name, error["name"]);
            assert_eq!(failure.message, error["message"]);
        } else {
            assert_eq!(result.unwrap(), case["expected"]);
            let mut canonical = input.clone();
            canonical
                .as_object_mut()
                .unwrap()
                .remove("workspaceAdapterResult");
            canonical["workspace"] = case["expected"]["workspace"].clone();
            assert_eq!(assess_subject(&canonical).unwrap(), case["expected"]);
        }
    }
}

#[test]
fn supports_coverage_without_policy_and_multiple_independent_profiles() {
    let mut input = fixture();
    let profile = input["environment"]["inventories"][1]
        .as_object_mut()
        .unwrap()
        .remove("profile")
        .unwrap();
    let report = assess_subject(&input).unwrap();
    assert_eq!(report["status"], "covered");
    assert_eq!(report["assessments"], json!([]));
    for n in [0, 1] {
        input["environment"]["inventories"][n]["profile"] = profile.clone();
    }
    let report = assess_subject(&input).unwrap();
    let assessments = &report["assessments"];
    assert_eq!(assessments.as_array().unwrap().len(), 2);
    assert_eq!(assessments[0]["workspaceId"], "implementation");
    assert_eq!(assessments[1]["workspaceId"], "intent");
    assert!(report.get("health").is_none());
    input["environment"]["requirements"][0]["reference"]["workspaceId"] = json!("intent");
    assert_eq!(
        invalid(&input, "unknown-relation")["at"]["requirementId"],
        "write-trace"
    );
}
