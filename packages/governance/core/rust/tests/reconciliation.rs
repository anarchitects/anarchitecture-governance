use anarchitects_governance_core::{
    architecture::{assess, reconcile},
    composition::assess_subject,
    snapshot::metric_snapshot,
};
use serde_json::{Value, json};

fn fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/generation.json")).unwrap()
}

fn run(f: &Value) -> Value {
    reconcile(&json!({"environment":f["environment"]}), &f["plan"]).unwrap()
}

fn outcome<'a>(report: &'a Value, id: &str) -> &'a Value {
    report["outcomes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["expectation"]["id"] == id)
        .unwrap()
}

fn checks(f: &mut Value) -> &mut Value {
    &mut f["environment"]["inventories"][2]["workspace"]["nodes"][0]["evidence"]
}

#[test]
fn positive_and_empty_coverage_never_imply_an_aggregate_verdict() {
    let mut f = fixture();
    let report = run(&f);
    assert_eq!(report["coverage"]["total"], 5);
    for stage in ["intent", "mapping", "capability", "verification"] {
        assert_eq!(report["coverage"][stage], json!({"verified":5}));
    }
    assert_eq!(
        report["coverage"]["requiredRealizations"],
        json!({"satisfied":1})
    );
    assert_eq!(report["coverage"]["outcomes"], json!({"satisfied":5}));
    assert_eq!(report["findings"], json!([]));
    assert_eq!(
        outcome(&report, "extension")["relations"],
        json!([{"workspaceId":"implementation","relationId":"api"}])
    );
    assert_eq!(outcome(&report, "method-boundary")["relations"], json!([]));
    assert!(report.get("health").is_none());
    let original = assess(&json!({"environment":f["environment"]}), &f["plan"]).unwrap();
    assert!(original.get("coverage").is_none());
    assert_eq!(report["mappings"], original["mappings"]);
    f["plan"]["expectations"] = json!([]);
    let empty = run(&f);
    assert_eq!(empty["coverage"]["total"], 0);
    assert_eq!(empty["coverage"]["outcomes"], json!({}));
}

#[test]
fn boundary_and_confirmed_absence_keep_separate_facts_in_the_same_snapshot() {
    let mut f = fixture();
    let workspace = &mut f["environment"]["inventories"][1]["workspace"];
    workspace["relations"][2]["kind"] = json!("dependency");
    // A second declared artifact has a reviewed mapping and a negative scan.
    workspace["nodes"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"worker","kind":"component","name":"Worker"}));
    let mut link = f["environment"]["links"][0].clone();
    link["id"] = json!("worker-link");
    link["to"]["nodeId"] = json!("worker");
    link["qualification"]
        .as_object_mut()
        .unwrap()
        .remove("versionRange");
    let mut scan = checks(&mut f)[0].clone();
    scan["id"] = json!("worker-scan");
    scan["metadata"]["subject"] = link["to"].clone();
    scan["metadata"]["present"] = json!(false);
    checks(&mut f).as_array_mut().unwrap().push(scan);
    f["environment"]["links"].as_array_mut().unwrap().push(link);
    let mut requirement = f["environment"]["requirements"][0].clone();
    requirement["id"] = json!("worker-evidence");
    requirement["evidenceId"] = json!("worker-scan");
    f["environment"]["requirements"]
        .as_array_mut()
        .unwrap()
        .push(requirement);
    let mut mapping = f["plan"]["mappings"][0].clone();
    mapping["id"] = json!("worker");
    mapping["candidateIds"] = json!(["worker-link"]);
    f["plan"]["mappings"].as_array_mut().unwrap().push(mapping);
    let mut expectation = f["plan"]["expectations"][0].clone();
    expectation["id"] = json!("worker-required");
    expectation["mappingId"] = json!("worker");
    expectation["evidence"]["requirementId"] = json!("worker-evidence");
    expectation["evidence"]["evidenceId"] = json!("worker-scan");
    f["plan"]["expectations"]
        .as_array_mut()
        .unwrap()
        .push(expectation);
    let report = run(&f);
    assert_eq!(report["findings"].as_array().unwrap().len(), 2);
    let boundary = &report["findings"][0];
    let absent = &report["findings"][1];
    assert_eq!(boundary["category"], "forbidden-dependency");
    assert_eq!(
        boundary["relations"],
        json!([{"workspaceId":"implementation","relationId":"method-pack"}])
    );
    assert_eq!(
        boundary["expectation"]["predicate"]["target"]["nodeId"],
        "method"
    );
    assert_eq!(boundary["observation"]["id"], "scan");
    assert_eq!(
        boundary["expectation"]["subject"],
        json!({"workspaceId":"intent","nodeId":"generate"})
    );
    assert_eq!(boundary["expectation"]["source"]["revision"], "design-4");
    assert_eq!(boundary["expectation"]["evidence"]["revision"], "run-12");
    assert_eq!(boundary["observation"]["metadata"]["revision"], "build-9");
    assert_eq!(absent["category"], "missing-realization");
    assert_eq!(absent["linkId"], "worker-link");
    assert_eq!(absent["observation"]["metadata"]["present"], false);
    assert_eq!(absent["implementation"]["nodeId"], "worker");
    assert_ne!(absent["id"], boundary["id"]);
    assert_eq!(
        report["coverage"]["requiredRealizations"],
        json!({"satisfied":1,"violated":1})
    );
    for finding in [boundary, absent] {
        assert_eq!(finding["status"], "violated");
        assert_eq!(finding["coverage"]["verification"], "verified");
        assert!(!finding["hint"].as_str().unwrap().is_empty());
    }
}

#[test]
fn missing_unsupported_or_failed_observations_do_not_prove_absence_or_compliance() {
    for (field, value, category) in [
        ("status", json!("unsupported"), "unsupported"),
        ("status", json!("error"), "unavailable"),
        ("status", json!("inaccessible"), "unavailable"),
        ("status", json!("unknown"), "unknown"),
        ("status", json!("incomplete"), "inconclusive"),
        ("revision", json!("old"), "stale-evidence"),
        ("environmentId", json!("prod"), "evidence-mismatch"),
    ] {
        let mut f = fixture();
        checks(&mut f)[0]["metadata"][field] = value;
        let report = run(&f);
        for id in ["realize", "method-boundary", "extension"] {
            let item = outcome(&report, id);
            assert_eq!(item["category"], category);
            assert_eq!(item["status"], "unverified");
        }
        assert_eq!(
            report["coverage"]["verification"],
            json!({"unverified":4,"verified":1})
        );
    }
    let mut f = fixture();
    checks(&mut f).as_array_mut().unwrap().remove(0);
    let missing = run(&f);
    assert_eq!(outcome(&missing, "realize")["category"], "missing-evidence");
    assert_eq!(
        outcome(&missing, "realize")["coverage"]["capability"],
        "verified"
    );
    f["environment"]["inventories"][2]["workspace"]["capabilities"] = json!([]);
    let unsupported = run(&f);
    assert_eq!(outcome(&unsupported, "realize")["category"], "unsupported");
    assert_eq!(
        unsupported["coverage"]["capability"],
        json!({"unverified":5})
    );
    assert_eq!(
        unsupported["coverage"]["verification"],
        json!({"not-checked":5})
    );
}

#[test]
fn intent_approval_and_proposed_links_are_separate_from_verification() {
    let mut f = fixture();
    f["plan"]["expectations"][0]["subject"] = f["environment"]["links"][1]["from"].clone();
    f["plan"]["expectations"][0]["mappingId"] = json!("discovery");
    let report = run(&f);
    let proposal = outcome(&report, "realize");
    assert_eq!(proposal["category"], "traceability-gap");
    assert_eq!(proposal["mappingDiagnostics"][0]["code"], "proposal");
    assert_eq!(proposal["coverage"]["mapping"], "unverified");
    assert_eq!(proposal["coverage"]["verification"], "not-checked");
    assert!(proposal["implementation"].is_null());
    for (field, value, expected) in [
        ("approvalState", json!("draft"), "unapproved-intent"),
        (
            "subject",
            json!({"workspaceId":"intent","nodeId":"unknown"}),
            "missing-intent",
        ),
        (
            "source",
            json!({"sourceId":"design","revision":"old","reference":"ADR-7"}),
            "intent-mismatch",
        ),
    ] {
        let mut changed = f.clone();
        changed["plan"]["expectations"][0][field] = value;
        assert_eq!(outcome(&run(&changed), "realize")["category"], expected);
    }
    f["environment"]["inventories"][0]["authority"] = json!("inferred");
    assert_eq!(run(&f)["coverage"]["intent"], json!({"unverified":5}));
    let mut inferred = fixture();
    let edge = &mut inferred["environment"]["inventories"][1]["workspace"]["relations"][2];
    edge["kind"] = json!("dependency");
    edge["authority"] = json!("inferred");
    assert_eq!(
        outcome(&run(&inferred), "method-boundary")["status"],
        "unverified"
    );
}

#[test]
fn only_observed_edges_can_establish_a_violation() {
    let mut f = fixture();
    let workspace = &mut f["environment"]["inventories"][1]["workspace"];
    let edges = workspace["relations"].as_array_mut().unwrap();
    edges[2]["kind"] = json!("dependency");
    for (id, authority) in [("a", "discovered"), ("guess", "inferred")] {
        let mut edge = edges[2].clone();
        edge["authority"] = json!(authority);
        edge["id"] = json!(id);
        edges.push(edge);
    }
    let report = run(&f);
    let violation = outcome(&report, "method-boundary");
    assert_eq!(violation["status"], "violated");
    assert_eq!(
        violation["relations"],
        json!([
            {"workspaceId":"implementation","relationId":"a"},
            {"workspaceId":"implementation","relationId":"method-pack"}
        ])
    );
    f["environment"]["inventories"][1]["workspace"]["relations"]
        .as_array_mut()
        .unwrap()
        .reverse();
    assert_eq!(report.to_string(), run(&f).to_string());
    f["environment"]["inventories"][1]["workspace"]["nodes"][2]["authority"] = json!("inferred");
    assert_eq!(
        outcome(&run(&f), "method-boundary")["diagnostic"],
        "unobserved-target"
    );
}

#[test]
fn freshness_is_anchored_to_the_explicit_instant() {
    let mut f = fixture();
    f["plan"]["expectations"][4]["evidence"]["maxAgeSeconds"] = json!(60);
    assert_eq!(outcome(&run(&f), "test")["diagnostic"], "unknown-freshness");
    for (observed, category) in [
        ("2026-01-02T00:59:00+01:00", "satisfied"),
        ("2026-01-01T23:58:59.999Z", "stale-evidence"),
        ("2026-01-02T00:00:01Z", "inconclusive"),
        ("invalid", "unknown"),
    ] {
        checks(&mut f)[1]["metadata"]["observedAt"] = json!(observed);
        assert_eq!(outcome(&run(&f), "test")["category"], category);
    }
}

#[test]
fn scope_planned_transitions_and_expiring_exceptions_keep_distinct_outcomes() {
    let mut f = fixture();
    checks(&mut f)[1]["metadata"]["conclusion"] = json!("partial");
    let report = run(&f);
    assert_eq!(report["findings"][0]["category"], "partial-evidence");
    let id = report["findings"][0]["id"].clone();
    f["plan"]["expectations"][4]["waiver"] =
        json!({"id":"w1","authority":"authoritative","expiresAt":"2026-01-04T00:00:00Z"});
    f["plan"]["expectations"][4]["effectiveFrom"] = json!("2026-01-03T00:00:00Z");
    let planned = run(&f);
    assert_eq!(outcome(&planned, "test")["category"], "planned-transition");
    assert_eq!(planned["findings"], json!([]));
    f["environment"]["asOf"] = json!("2026-01-03T00:00:00Z");
    let waived = run(&f);
    assert_eq!(waived["findings"][0]["id"], id);
    assert_eq!(waived["findings"][0]["baseStatus"], "partial");
    assert_eq!(waived["findings"][0]["status"], "waived");
    f["environment"]["asOf"] = json!("2026-01-04T00:00:00Z");
    assert_eq!(run(&f)["findings"][0]["status"], "partial");
    f["plan"]["expectations"][4]["environmentId"] = json!("production");
    let other = run(&f);
    let out = outcome(&other, "test");
    assert_eq!(out["category"], "outside-environment");
    assert_eq!(out["status"], "not-applicable");
    assert!(out["observation"].is_null());
    assert!(out["linkId"].is_null());
}

#[test]
fn deterministic_snapshots_preserve_local_policy_results() {
    let mut f = fixture();
    let sample: Value =
        serde_json::from_str(include_str!("fixtures/composed-assessment.json")).unwrap();
    f["environment"]["inventories"][1]["profile"] =
        sample["environment"]["inventories"][1]["profile"].clone();
    let report = run(&f);
    let member = &f["environment"]["inventories"][1];
    let local = assess_subject(&json!({
        "workspace":member["workspace"], "profile":member["profile"],
        "asOf":f["environment"]["asOf"]
    }))
    .unwrap();
    let snapshot = metric_snapshot(
        &local["assessment"],
        &json!({"environmentId":"generation","asOf":f["environment"]["asOf"],
        "sourceId":"inventory","revision":"build-9","authority":"discovered","workspaceId":"implementation"}),
    );
    assert_eq!(report["localSnapshots"], json!([snapshot]));
    for path in [
        "/environment/links",
        "/environment/inventories/1/workspace/nodes",
        "/environment/inventories/1/workspace/relations",
        "/environment/inventories",
        "/environment/requirements",
        "/plan/mappings",
        "/plan/expectations",
    ] {
        f.pointer_mut(path)
            .unwrap()
            .as_array_mut()
            .unwrap()
            .reverse();
    }
    assert_eq!(report.to_string(), run(&f).to_string());
    f["environment"]["links"][0]["to"]["nodeId"] = json!("missing");
    let invalid = run(&f);
    assert_eq!(invalid["status"], "invalid");
    assert!(invalid.get("coverage").is_none());
}
