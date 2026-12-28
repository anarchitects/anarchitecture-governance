use anarchitects_governance_core::architecture::{propose_remediation, reconcile};
use serde_json::{Value, json};

fn fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/generation.json")).unwrap()
}

fn run(f: &Value) -> Value {
    reconcile(&json!({"environment":f["environment"]}), &f["plan"]).unwrap()
}

fn plan(report: &Value) -> Value {
    propose_remediation(report, &json!({"version":1})).unwrap()
}

fn id<'a>(report: &'a Value, expectation: &str) -> &'a str {
    report["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["expectation"]["id"] == expectation)
        .unwrap()["id"]
        .as_str()
        .unwrap()
}

fn proposal<'a>(plan: &'a Value, finding: &str) -> &'a Value {
    plan["proposals"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| {
            p["findingIds"]
                .as_array()
                .unwrap()
                .iter()
                .any(|id| id == finding)
        })
        .unwrap()
}

fn boundary() -> Value {
    let mut f = fixture();
    f["environment"]["inventories"][1]["workspace"]["relations"][2]["kind"] = json!("dependency");
    f
}

fn shared() -> Value {
    let mut f = boundary();
    for (name, decision) in [
        ("independent-providers", "ADR-8"),
        ("engine-portability", "ADR-9"),
    ] {
        let mut policy = f["plan"]["expectations"][1].clone();
        policy["id"] = json!(name);
        policy["source"]["reference"] = json!(decision);
        policy["diagnosticRef"] = json!(format!("architecture/{name}"));
        f["plan"]["expectations"]
            .as_array_mut()
            .unwrap()
            .push(policy);
    }
    run(&f)
}

fn independent() -> Value {
    let mut f = boundary();
    let w = &mut f["environment"]["inventories"][1]["workspace"];
    w["relations"][3]["kind"] = json!("dependency");
    w["relations"].as_array_mut().unwrap().remove(1);
    f["environment"]["inventories"][2]["workspace"]["nodes"][0]["evidence"][1]["metadata"]["conclusion"] =
        json!("failure");
    run(&f)
}

#[test]
fn three_decisions_one_observed_dependency_one_proposal_then_verify_all_three() {
    let r = shared();
    assert_eq!(r["findings"].as_array().unwrap().len(), 3);
    let mut input = json!({"version":1,"annotations":{}});
    input["annotations"][id(&r, "method-boundary")] = json!({
        "reference":"inventory-review-7","owner":"engine-team","weight":3,"impact":["public-api"]});
    input["annotations"][id(&r, "independent-providers")] = json!({
        "reference":"release-review-3","weight":7,"impact":["public-api","pack-loading"]});
    let result = propose_remediation(&r, &input).unwrap();
    assert_eq!(result["mode"], "advisory");
    assert_eq!(result["findings"], r["findings"]);
    assert_eq!(result["coverage"], r["coverage"]);
    assert_eq!(
        result["mappings"][1]["selected"]["qualification"]["confidence"],
        1
    );
    assert_eq!(result["proposals"].as_array().unwrap().len(), 1);
    let upstream = &result["proposals"][0];
    assert_eq!(upstream["owner"], "engine-team");
    assert_eq!(upstream["weight"], 7);
    assert_eq!(upstream["impact"], json!(["pack-loading", "public-api"]));
    assert_eq!(upstream["intervention"], "implementation");
    assert_eq!(
        upstream["hypothesis"]["relation"],
        json!({"workspaceId":"implementation","relationId":"method-pack"})
    );
    assert_eq!(upstream["hypothesis"]["revision"], "build-9");
    assert_eq!(upstream["hypothesis"].get("confidence"), Some(&Value::Null));
    assert_eq!(upstream["findingIds"].as_array().unwrap().len(), 3);
    assert_eq!(
        result["steps"][0],
        json!({"kind":"review","proposalIds":[upstream["id"]]})
    );
    assert_eq!(result["steps"][1]["kind"], "verify");
    assert_eq!(result["steps"][1]["findingIds"], upstream["findingIds"]);
    assert_eq!(result["diagnostics"], json!([]));
}

#[test]
fn superseding_decision_prompts_review_without_overwriting_the_observed_breach() {
    let r = run(&boundary());
    let finding = id(&r, "method-boundary");
    let context = json!({"version":1,"annotations":{(finding):{
        "reference":"ADR-12","architectureReview":"The approved replacement superseded ADR-7."
    }}});
    let result = propose_remediation(&r, &context).unwrap();
    assert_eq!(result["annotations"], context["annotations"]);
    assert_eq!(result["findings"][0]["status"], "violated");
    assert_eq!(
        result["findings"][0]["relations"][0]["relationId"],
        "method-pack"
    );
    assert_eq!(
        proposal(&result, finding)["intervention"],
        "architecture-review"
    );
    assert!(proposal(&result, finding)["hypothesis"].is_null());
    let mut outdated = fixture();
    outdated["plan"]["expectations"][0]["source"]["revision"] = json!("old-decision");
    let p = plan(&run(&outdated));
    assert_eq!(p["proposals"][0]["intervention"], "architecture-review");
}

#[test]
fn insufficient_evidence_does_not_invent_a_cause_or_an_owner() {
    let mut f = boundary();
    f["environment"]["inventories"][2]["workspace"]["nodes"][0]["evidence"][0]["metadata"]["status"] =
        json!("inaccessible");
    let r = run(&f);
    let output = plan(&r);
    assert_eq!(output["proposals"].as_array().unwrap().len(), 4);
    for p in output["proposals"].as_array().unwrap() {
        assert_eq!(p["intervention"], "evidence-collection");
        assert_eq!(p["unknowns"], json!(["cause", "owner", "impact"]));
        assert!(p["owner"].is_null() && p["weight"].is_null() && p["hypothesis"].is_null());
        assert!(p.get("priority").is_none() && p.get("effort").is_none());
    }
    assert_eq!(output["diagnostics"][0]["reason"], "missing-weight");
    assert_eq!(output["findings"][0]["diagnostic"], "inaccessible-evidence");

    f["plan"]["mappings"][0]["candidateIds"] = json!([]);
    let unmapped = plan(&run(&f));
    assert_eq!(unmapped["proposals"][0]["intervention"], "mapping-review");
    assert!(unmapped["proposals"][0]["hypothesis"].is_null());
}

#[test]
fn constraints_precede_weights_and_equal_ready_weights_explain_a_tie() {
    let r = independent();
    let first = id(&r, "method-boundary");
    let second = id(&r, "target-boundary");
    let third = id(&r, "extension");
    let last = id(&r, "test");
    let mut input = json!({"version":1,"annotations":{},"constraints":[
        {"before":first,"after":second,"reason":"Verify provider isolation first."},
        {"before":second,"after":last,"reason":"Recheck the contract with both boundaries restored."}
    ]});
    for (finding, weight) in [(first, 2), (second, 8), (third, 2), (last, 10)] {
        input["annotations"][finding] = json!({"reference":"ranking-1","weight":weight});
    }
    let result = propose_remediation(&r, &input).unwrap();
    assert_eq!(result["proposals"].as_array().unwrap().len(), 4);
    assert_eq!(result["diagnostics"][0]["code"], "ambiguous-order");
    assert_eq!(result["diagnostics"][0]["reason"], "equal-weight");
    assert_eq!(
        result["steps"][0]["proposalIds"].as_array().unwrap().len(),
        2
    );
    assert_eq!(
        result["steps"][2]["proposalIds"],
        json!([proposal(&result, second)["id"]])
    );
    assert_eq!(
        result["steps"][4]["proposalIds"],
        json!([proposal(&result, last)["id"]])
    );
    assert_eq!(
        proposal(&result, second)["requires"],
        json!([proposal(&result, first)["id"]])
    );
    input["annotations"][third]["weight"] = json!(1);
    let ordered = propose_remediation(&r, &input).unwrap();
    assert_eq!(ordered["diagnostics"], json!([]));
    for (index, finding) in [first, second, last, third].iter().enumerate() {
        assert_eq!(
            ordered["steps"][index * 2 + 1]["findingIds"],
            json!([finding])
        );
    }
    let mut shuffled = r.clone();
    for key in ["findings", "outcomes", "mappings", "sources"] {
        shuffled[key].as_array_mut().unwrap().reverse();
    }
    input["constraints"].as_array_mut().unwrap().reverse();
    assert_eq!(
        propose_remediation(&shuffled, &input).unwrap().to_string(),
        ordered.to_string()
    );
}

#[test]
fn cycles_exclude_only_blocked_proposals_and_explain_their_dependents() {
    let r = independent();
    let a = id(&r, "method-boundary");
    let b = id(&r, "target-boundary");
    let c = id(&r, "test");
    let free = id(&r, "extension");
    let input = json!({"version":1,"constraints":[
        {"before":a,"after":b,"reason":"Provider first."},
        {"before":b,"after":a,"reason":"Target first."},
        {"before":a,"after":c,"reason":"Requires isolation."}
    ]});
    let result = propose_remediation(&r, &input).unwrap();
    assert_eq!(result["steps"].as_array().unwrap().len(), 2);
    assert_eq!(result["steps"][1]["findingIds"], json!([free]));
    let diagnostics = result["diagnostics"].as_array().unwrap();
    let cycle = diagnostics.iter().find(|d| d["code"] == "cycle").unwrap();
    assert_eq!(cycle["proposalIds"].as_array().unwrap().len(), 2);
    assert!(
        diagnostics
            .iter()
            .any(|d| d["code"] == "blocked-by-cycle"
                && d["proposalId"] == proposal(&result, c)["id"])
    );
    assert_eq!(result["constraints"].as_array().unwrap().len(), 3);
}

#[test]
fn waived_satisfied_and_planned_checks_have_no_interventions() {
    let mut f = boundary();
    f["plan"]["expectations"][1]["waiver"] =
        json!({"id":"transition","authority":"authoritative","expiresAt":"2026-03-01T00:00:00Z"});
    f["plan"]["expectations"][0]["effectiveFrom"] = json!("2026-02-01T00:00:00Z");
    let r = run(&f);
    let p = plan(&r);
    assert_eq!(p["findings"][0]["status"], "waived");
    assert_eq!(p["proposals"], json!([]));
    assert_eq!(p["steps"], json!([]));
    assert!(
        propose_remediation(
            &r,
            &json!({"version":1,"annotations":{(id(&r,"method-boundary")):{"reference":"old"}}})
        )
        .is_err()
    );
    assert_eq!(plan(&run(&fixture()))["proposals"], json!([]));
}

#[test]
fn reject_unknown_dependencies_unattributed_claims_and_partial_reports() {
    let mut r = shared();
    let first = id(&r, "method-boundary");
    for context in [
        json!({"version":1,"constraints":[{"before":"absent","after":first,"reason":"stale"}]}),
        json!({"version":1,"annotations":{(first):{"owner":"invented"}}}),
        json!({"version":1,"annotations":{(first):{"reference":" ","weight":99}}}),
        json!({"version":1,"execute":true}),
        json!({"version":2}),
    ] {
        assert!(propose_remediation(&r, &context).is_err());
    }
    r["findings"].as_array_mut().unwrap().pop();
    assert!(propose_remediation(&r, &json!({"version":1})).is_err());
    assert!(propose_remediation(&json!({"status":"invalid"}), &json!({"version":1})).is_err());
}

#[test]
fn ambiguous_edges_and_conflicting_owners_are_never_resolved_by_input_order() {
    let mut f = boundary();
    let w = &mut f["environment"]["inventories"][1]["workspace"];
    let mut edge = w["relations"][2].clone();
    edge["id"] = json!("second-edge");
    w["relations"].as_array_mut().unwrap().push(edge);
    let output = plan(&run(&f));
    assert_eq!(
        output["findings"][0]["relations"].as_array().unwrap().len(),
        2
    );
    assert_eq!(output["proposals"][0]["intervention"], "triage");
    assert!(output["proposals"][0]["hypothesis"].is_null());

    let r = shared();
    let a = id(&r, "method-boundary");
    let b = id(&r, "engine-portability");
    let c = json!({"version":1,"annotations":{
        (a):{"reference":"owners-1","owner":"team-a"},
        (b):{"reference":"owners-2","owner":"team-b"}
    },"constraints":[{"before":a,"after":b,"reason":"Requires separate releases."}]});
    let result = propose_remediation(&r, &c).unwrap();
    let p = proposal(&result, a);
    assert!(p["owner"].is_null());
    assert_eq!(p["unknowns"], json!(["conflicting-owners", "impact"]));
    assert_eq!(result["diagnostics"][0]["code"], "cycle");
    assert_eq!(result["diagnostics"][0]["proposalIds"], json!([p["id"]]));
    assert_eq!(result["steps"], json!([]));
}

#[test]
fn shared_boundary_requires_matching_workspace_revision_and_verified_coverage() {
    for (path, value) in [
        ("/relations/0/workspaceId", json!("another-workspace")),
        ("/observation/metadata/revision", json!("old-build")),
        ("/coverage/verification", json!("unverified")),
    ] {
        let mut r = shared();
        let finding = r["findings"][0]["id"].clone();
        for key in ["findings", "outcomes"] {
            let item = r[key]
                .as_array_mut()
                .unwrap()
                .iter_mut()
                .find(|f| f["id"] == finding)
                .unwrap();
            *item.pointer_mut(path).unwrap() = value.clone();
        }
        assert!(propose_remediation(&r, &json!({"version":1})).is_err());
    }
}
