//! Offline trace for hosts that compose independent workspace inventories.
//! `fixtures/core-migration.json` is a complete v1 request in canonical ID order.
//! The link kinds describe this example only. Core resolves their endpoints.

use anarchitects_governance_core::composition::assess_subject;
use serde_json::{Value, json};

fn migration() -> Value {
    serde_json::from_str(include_str!("fixtures/core-migration.json")).unwrap()
}

fn inventory<'a>(environment: &'a Value, id: &str) -> &'a Value {
    environment["inventories"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["workspace"]["id"] == id)
        .unwrap_or_else(|| panic!("missing workspace {id}"))
}

#[test]
fn traces_design_and_planning_to_the_same_package_and_its_test_run() {
    let input = migration();
    let report = assess_subject(&input).unwrap();
    let environment = &report["environment"];
    assert_eq!(environment, &input["environment"]);
    assert_eq!(report["diagnostics"], json!([]));

    let node = |workspace: &str, id: &str| json!({"workspaceId": workspace, "nodeId": id});
    let links = environment["links"].as_array().unwrap();
    let follow = |from: &Value, kind: &str| {
        let link = links
            .iter()
            .find(|l| l["from"] == *from && l["kind"] == kind)
            .unwrap_or_else(|| panic!("missing {kind} link from {from}"));
        &link["to"]
    };
    let project = follow(&node("architecture", "core"), "implemented-by");
    assert_eq!(project, &node("code", "core"));
    let package = follow(project, "packaged-as");
    assert_eq!(package, &node("repository", "core"));
    let issue = follow(&node("planning", "17"), "tracks");
    assert_eq!(issue, &node("issues", "17"));
    assert_eq!(follow(issue, "migrates"), package);
    assert_eq!(
        follow(&node("data", "model.shop.quality"), "supplies"),
        &node("architecture", "quality")
    );

    let run = follow(package, "tested-by");
    assert_eq!(run, &node("ci", "run-42"));
    assert_eq!(report["coverage"][0]["requirement"]["reference"], *package);
    assert_eq!(report["coverage"][1]["requirement"]["reference"], *run);
    let ci = &inventory(environment, "ci")["workspace"];
    assert_eq!(ci["relations"][0]["sourceNodeId"], "check");
    assert_eq!(ci["relations"][0]["targetNodeId"], run["nodeId"]);

    // Coverage confirms that the requested records exist, even for a failed run.
    assert_eq!(report["status"], "covered");
    let run_node = ci["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["id"] == run["nodeId"])
        .unwrap();
    let evidence = &run_node["evidence"][0];
    assert_eq!(
        evidence["id"],
        report["coverage"][1]["requirement"]["evidenceId"]
    );
    assert_eq!(
        evidence["metadata"]["revision"],
        inventory(environment, "repository")["revision"]
    );
    assert_eq!(evidence["metadata"]["conclusion"], "failure");
    let local = &report["assessments"][0];
    assert_eq!(local["workspaceId"], project["workspaceId"]);
    assert!(
        local["assessment"]["violations"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v["ruleId"] == "ownership-presence" && v["subjectId"] == project["nodeId"])
    );
}

#[test]
fn reordering_sources_and_records_preserves_the_serialized_report() {
    let mut input = migration();
    let expected = assess_subject(&input).unwrap().to_string();
    let environment = &mut input["environment"];
    for inventory in environment["inventories"].as_array_mut().unwrap() {
        inventory["workspace"]["nodes"]
            .as_array_mut()
            .unwrap()
            .reverse();
    }
    for field in ["inventories", "links", "requirements"] {
        environment[field].as_array_mut().unwrap().reverse();
    }
    assert_eq!(assess_subject(&input).unwrap().to_string(), expected);
}

#[test]
fn missing_ci_evidence_leaves_the_package_covered_and_local_findings_intact() {
    let mut input = migration();
    let baseline = assess_subject(&input).unwrap();
    let ci = input["environment"]["inventories"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|i| i["workspace"]["id"] == "ci")
        .unwrap();
    let run = ci["workspace"]["nodes"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|n| n["id"] == "run-42")
        .unwrap();
    run.as_object_mut().unwrap().remove("evidence");
    let report = assess_subject(&input).unwrap();
    assert_eq!(report["status"], "unverified");
    assert_eq!(report["diagnostics"], json!([]));
    assert_eq!(report["coverage"][0]["status"], "covered");
    let gap = &report["coverage"][1];
    assert_eq!(gap["requirement"]["id"], "tests");
    assert_eq!(gap["status"], "unverified");
    assert_eq!(gap["gaps"], json!(["missing-evidence"]));
    assert_eq!(report["assessments"], baseline["assessments"]);
}

#[test]
fn invalid_package_reference_withholds_partial_results() {
    let mut input = migration();
    let link = input["environment"]["links"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|l| l["id"] == "validation")
        .unwrap();
    link["from"].as_object_mut().unwrap().remove("workspaceId");
    let report = assess_subject(&input).unwrap();
    assert_eq!(report["status"], "invalid");
    assert_eq!(
        report["diagnostics"],
        json!([{
            "code": "ambiguous-reference", "at": {"linkId": "validation"},
            "endpoint": "from", "reference": {"nodeId": "core"}
        }])
    );
    assert!(report.get("coverage").is_none());
    assert!(report.get("assessments").is_none());
}
