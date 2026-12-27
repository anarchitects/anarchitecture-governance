use anarchitects_governance_runtime::{assess_subject, validate, validated_defaults};
use serde_json::{Value, json};

fn fixture() -> Value {
    serde_json::from_str(include_str!(
        "../../core/rust/tests/fixtures/composed-assessment.json"
    ))
    .unwrap()
}

#[test]
fn preserves_single_workspace_artifacts_for_both_input_forms() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("../../core/tests/conformance/v1/cases.json")).unwrap();
    let mut checked = 0;
    for case in cases.iter().filter(|case| {
        case["operation"] == "buildGovernanceAssessmentArtifacts" && case.get("expected").is_some()
    }) {
        let mut input = case["args"][0].clone();
        assert_eq!(assess_subject(input.clone()).unwrap(), case["expected"]);
        input
            .as_object_mut()
            .unwrap()
            .remove("workspaceAdapterResult");
        input["workspace"] = case["expected"]["workspace"].clone();
        assert_eq!(assess_subject(input).unwrap(), case["expected"]);
        checked += 1;
    }
    assert!(checked > 0);
}

#[test]
fn rejects_missing_mixed_or_malformed_subjects() {
    for input in [
        json!({}),
        json!({"workspace": null}),
        json!({"workspace": {}, "workspaceAdapterResult": {}}),
        json!({"workspace": {}, "workspaceAdapterResult": null}),
        json!({"environment": null}),
    ] {
        assert_eq!(assess_subject(input).unwrap_err().code, "invalid_config");
    }
    for field in ["workspace", "workspaceAdapterResult", "profile", "asOf"] {
        let mut input = fixture();
        input[field] = json!({});
        assert_eq!(assess_subject(input).unwrap_err().code, "invalid_config");
    }
    let mut input = fixture();
    input["environment"]["profile"] = json!({});
    assert_eq!(assess_subject(input).unwrap_err().code, "invalid_config");
}

#[test]
fn standalone_defaults_stay_local_and_explicit_overrides_win() {
    let member = &fixture()["environment"]["inventories"][1];
    let mut defaults = member["profile"].clone();
    // The composition fixture deliberately has no layers.
    assert!(validated_defaults(Some(defaults.clone())).is_err());
    defaults["layers"] = json!(["app"]);
    let mut profile = json!({"ownership":{"required":false}});
    let defaults = validated_defaults(Some(defaults)).unwrap();
    assert!(validate::prepare_profile(&mut profile, defaults).is_empty());
    let mut input = json!({"workspace":member["workspace"], "profile":profile});
    let result = assess_subject(input.clone()).unwrap();
    assert_eq!(result["assessment"]["profile"], "implementation-policy");
    assert!(
        result["violations"]
            .as_array()
            .unwrap()
            .iter()
            .all(|v| v["ruleId"] != "ownership-presence")
    );
    input["profile"]["ownership"]["required"] = json!("true");
    let error = assess_subject(input).unwrap_err();
    assert_eq!(error.code, "invalid_profile");
    assert_eq!(error.details["issues"][0]["path"], "/ownership/required");
    assert_eq!(
        assess_subject(json!({"workspace":{}})).unwrap_err().code,
        "invalid_profile"
    );
}

#[test]
fn invalid_local_profiles_identify_the_same_source_in_either_order() {
    let mut input = fixture();
    let members = &mut input["environment"]["inventories"];
    members[1]["profile"]["health"]["statusThresholds"]["warningMinScore"] = json!(95);
    members[0]["profile"] = Value::Null;
    let error = assess_subject(input.clone()).unwrap_err();
    assert_eq!(error.code, "invalid_profile");
    assert_eq!(error.details["sourceId"], "code");
    assert_eq!(error.details["workspaceId"], "implementation");
    assert_eq!(
        error.details["issues"][0]["path"],
        "/health/statusThresholds"
    );
    input["environment"]["inventories"]
        .as_array_mut()
        .unwrap()
        .reverse();
    assert_eq!(
        assess_subject(input.clone()).unwrap_err().details,
        error.details
    );
    input["environment"]["inventories"][1]
        .as_object_mut()
        .unwrap()
        .remove("profile");
    assert_eq!(
        assess_subject(input).unwrap_err().details["sourceId"],
        "design"
    );
}

#[test]
fn inventory_profiles_are_opt_in_and_scores_stay_local() {
    let mut input = fixture();
    let profile = input["environment"]["inventories"][1]
        .as_object_mut()
        .unwrap()
        .remove("profile")
        .unwrap();
    let context = assess_subject(input.clone()).unwrap();
    assert_eq!(context["status"], "covered");
    assert_eq!(context["assessments"], json!([]));
    let members = &mut input["environment"]["inventories"];
    members[1]["profile"] = profile.clone();
    members[0]["profile"] = profile;
    members[0]["profile"]["name"] = json!("design-policy");
    members[0]["profile"]["ownership"]["required"] = json!(false);
    members[2]["workspace"]["diagnostics"] = json!([{"code":"partial","message":"Sampling"}]);
    let result = assess_subject(input.clone()).unwrap();
    assert_eq!(result["coverage"], context["coverage"]);
    assert!(result.get("health").is_none() && result.get("score").is_none());
    let local = result["assessments"].as_array().unwrap();
    assert_eq!(local.len(), 2);
    for (item, id, name) in [
        (&local[0], "implementation", "implementation-policy"),
        (&local[1], "intent", "design-policy"),
    ] {
        assert_eq!(item["workspaceId"], id);
        assert_eq!(item["assessment"]["profile"], name);
        assert!(item["assessment"]["health"]["score"].is_number());
    }
    let evidence = &result["environment"]["inventories"][0];
    assert_eq!(evidence["sourceId"], "observations");
    assert_eq!(evidence["workspace"]["diagnostics"][0]["code"], "partial");
    input["environment"]["inventories"]
        .as_array_mut()
        .unwrap()
        .reverse();
    assert_eq!(
        assess_subject(input).unwrap().to_string(),
        result.to_string()
    );
}

#[test]
fn coverage_gaps_cannot_borrow_from_another_inventory_or_change_local_policy() {
    let mut input = fixture();
    let covered = assess_subject(input.clone()).unwrap();
    assert_eq!(covered["status"], "covered");
    let policy = &covered["assessments"];
    assert!(
        !policy[0]["assessment"]["violations"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    // The implementation still supplies its own trace and capability.
    let sample = &mut input["environment"]["inventories"][2]["workspace"];
    sample["capabilities"] = json!([]);
    sample["nodes"][0]["evidence"] = json!([]);
    let report = assess_subject(input.clone()).unwrap();
    assert_eq!(report["status"], "unverified");
    assert_eq!(
        report["coverage"][0]["gaps"],
        json!(["missing-capability", "missing-evidence"])
    );
    assert_eq!(report["coverage"][1]["status"], "covered");
    assert_eq!(&report["assessments"], policy);

    let sample = &mut input["environment"]["inventories"][2]["workspace"];
    sample["capabilities"] = json!([{"id":"trace","version":"2"}]);
    sample["nodes"][0]["evidence"] = json!([{"id":"trace","type":"a"},{"id":"trace","type":"b"}]);
    let report = assess_subject(input.clone()).unwrap();
    assert_eq!(report["status"], "unverified");
    assert_eq!(
        report["coverage"][0]["gaps"],
        json!(["version-mismatch", "ambiguous-evidence"])
    );
    assert_eq!(&report["assessments"], policy);

    input["environment"]["requirements"] = json!([]);
    let report = assess_subject(input).unwrap();
    assert_eq!(report["status"], "not-assessed");
    assert_eq!(&report["assessments"], policy);
}

#[test]
fn broken_references_return_qualified_diagnostics_without_partial_assessments() {
    let mut input = fixture();
    input["environment"]["links"][0]["to"]["nodeId"] = json!("missing");
    let report = assess_subject(input.clone()).unwrap();
    assert_eq!(report["status"], "invalid");
    let diagnostic = &report["diagnostics"][0];
    assert_eq!(diagnostic["code"], "unknown-node");
    assert_eq!(diagnostic["at"]["linkId"], "observed");
    assert_eq!(diagnostic["reference"]["workspaceId"], "evidence");
    assert!(report.get("assessments").is_none() && report.get("coverage").is_none());
    assert_eq!(
        assess_subject(input).unwrap().to_string(),
        report.to_string()
    );
}
