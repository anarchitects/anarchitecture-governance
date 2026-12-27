use anarchitects_governance_core::{architecture::assess, composition::assess_subject};
use serde_json::{Value, json};

fn fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/generation.json")).unwrap()
}

fn run(f: &Value) -> Value {
    assess(&json!({"environment": f["environment"]}), &f["plan"]).unwrap()
}

fn outcome<'a>(report: &'a Value, id: &str) -> &'a Value {
    report["outcomes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["expectation"]["id"] == id)
        .unwrap()
}

fn evidence(f: &mut Value) -> &mut Value {
    &mut f["environment"]["inventories"][2]["workspace"]["nodes"][0]["evidence"]
}

fn add_candidate(f: &mut Value, id: &str, target: &str) {
    let links = f["environment"]["links"].as_array_mut().unwrap();
    let mut link = links[0].clone();
    link["id"] = json!(id);
    link["to"]["nodeId"] = json!(target);
    link["qualification"]
        .as_object_mut()
        .unwrap()
        .remove("versionRange");
    links.push(link);
    f["plan"]["mappings"][0]["candidateIds"]
        .as_array_mut()
        .unwrap()
        .push(json!(id));
}

#[test]
fn configured_packs_and_generic_dependencies_are_permitted_but_hard_dependencies_are_not() {
    let mut f = fixture();
    let report = run(&f);
    assert_eq!(report["outcomes"].as_array().unwrap().len(), 5);
    assert!(
        report["outcomes"]
            .as_array()
            .unwrap()
            .iter()
            .all(|o| o["status"] == "satisfied")
    );
    assert_eq!(report["findings"], json!([]));
    let graph = &mut f["environment"]["inventories"][1]["workspace"];
    graph["relations"][2]["kind"] = json!("dependency");
    graph["relations"][1]["kind"] = json!("unrelated");
    let report = run(&f);
    assert_eq!(outcome(&report, "target-boundary")["status"], "satisfied");
    for id in ["method-boundary", "extension"] {
        let o = outcome(&report, id);
        assert_eq!(o["status"], "violated");
        assert!(report["findings"].as_array().unwrap().contains(o));
        assert_eq!(o["expectation"]["version"], "1.2");
        assert_eq!(
            o["expectation"]["source"],
            f["plan"]["expectations"][0]["source"]
        );
        assert_eq!(
            o["expectation"]["diagnosticRef"],
            format!("architecture/{id}")
        );
    }
    evidence(&mut f)[0]["metadata"]["present"] = json!(false);
    assert_eq!(outcome(&run(&f), "realize")["status"], "violated");
}

#[test]
fn evidence_must_be_current_scoped_supported_and_complete() {
    for (path, value, code) in [
        (
            "/environment/inventories/2/workspace/capabilities",
            json!([]),
            "coverage-gap",
        ),
        (
            "/environment/inventories/2/workspace/capabilities/0/version",
            json!("2"),
            "coverage-gap",
        ),
        (
            "/environment/inventories/2/workspace/nodes/0/evidence",
            json!([]),
            "coverage-gap",
        ),
        (
            "/environment/inventories/2/authority",
            json!("inferred"),
            "wrong-evidence-source",
        ),
        (
            "/environment/inventories/2/revision",
            json!("run-1"),
            "stale-evidence",
        ),
        (
            "/environment/inventories/1/authority",
            json!("intended"),
            "unobserved-implementation",
        ),
        (
            "/plan/expectations/0/evidence/reference/workspaceId",
            json!("elsewhere"),
            "wrong-requirement",
        ),
        (
            "/plan/expectations/0/source/revision",
            json!("design-1"),
            "wrong-intent-revision",
        ),
        (
            "/plan/expectations/0/authority",
            json!("documented"),
            "unapproved-expectation",
        ),
        (
            "/plan/expectations/0/approvalState",
            json!("draft"),
            "unapproved-expectation",
        ),
        (
            "/plan/expectations/0/targetWorkspaceId",
            json!("other"),
            "wrong-mapping-scope",
        ),
        (
            "/plan/expectations/0/mappingId",
            json!("missing"),
            "unverified-mapping",
        ),
    ] {
        let mut f = fixture();
        *f.pointer_mut(path).unwrap() = value;
        let r = run(&f);
        let o = outcome(&r, "realize");
        assert_eq!(o["status"], "unverified", "{path}");
        assert_eq!(o["diagnostic"], code, "{path}");
        if code == "coverage-gap" {
            assert!(!o["coverageGaps"].as_array().unwrap().is_empty());
        }
    }
    for (key, value, code) in [
        ("status", json!("unsupported"), "unsupported-evidence"),
        ("status", json!("inaccessible"), "inaccessible-evidence"),
        ("status", json!("partial"), "insufficient-evidence"),
        ("revision", json!("old"), "stale-evidence"),
        ("environmentId", json!("elsewhere"), "wrong-evidence-scope"),
        (
            "subject",
            json!({"workspaceId":"wrong","nodeId":"engine"}),
            "wrong-evidence-scope",
        ),
        ("completeRelations", json!([]), "incomplete-relations"),
    ] {
        let mut f = fixture();
        evidence(&mut f)[0]["metadata"][key] = value;
        let report = run(&f);
        for id in ["method-boundary", "extension"] {
            assert_eq!(outcome(&report, id)["status"], "unverified");
            assert_eq!(outcome(&report, id)["diagnostic"], code);
        }
    }
}

#[test]
fn a_retained_report_does_not_override_an_unavailable_adapter() {
    for status in ["unsupported", "inaccessible", "stale"] {
        let mut f = fixture();
        f["environment"]["inventories"][2]["workspace"]["capabilities"][0]["status"] =
            json!(status);
        let report = run(&f);
        let realization = outcome(&report, "realize");
        assert_eq!(realization["coverageGaps"], json!([]));
        assert_eq!(realization["status"], "unverified");
        assert_eq!(realization["diagnostic"], format!("{status}-capability"));
        assert_eq!(outcome(&report, "test")["status"], "satisfied");
    }
}

#[test]
fn distinguish_non_applicability_unknown_partial_and_waived_without_overwriting_compliance() {
    let mut f = fixture();
    for (conclusion, status) in [
        ("failure", "violated"),
        ("partial", "partial"),
        ("unknown", "unverified"),
    ] {
        evidence(&mut f)[1]["metadata"]["conclusion"] = json!(conclusion);
        assert_eq!(outcome(&run(&f), "test")["status"], status);
    }
    f["plan"]["expectations"][4]["waiver"] =
        json!({"id":"W-1","authority":"authoritative","expiresAt":"2026-01-03T00:00:00Z"});
    assert_eq!(outcome(&run(&f), "test")["status"], "unverified");
    evidence(&mut f)[1]["metadata"]["conclusion"] = json!("failure");
    let report = run(&f);
    assert_eq!(outcome(&report, "test")["status"], "waived");
    assert_eq!(report["findings"][0]["baseStatus"], "violated");
    f["environment"]["asOf"] = json!("2026-01-03T00:00:00Z");
    assert_eq!(outcome(&run(&f), "test")["status"], "violated");
    f["plan"]["expectations"][4]["environmentId"] = json!("elsewhere");
    assert_eq!(outcome(&run(&f), "test")["status"], "not-applicable");
}

#[test]
fn reviewed_mapping_survives_rename_and_high_confidence_never_approves_a_guess() {
    let mut f = fixture();
    let before = run(&f);
    f["environment"]["inventories"][1]["workspace"]["nodes"][0]["name"] = json!("Renamed");
    f["environment"]["inventories"][1]["workspace"]["nodes"][2]["name"] =
        json!("Reusable generation engine");
    assert_eq!(run(&f), before);
    assert_eq!(
        before["mappings"][1]["selected"],
        f["environment"]["links"][0]
    );
    f["plan"]["expectations"][0]["mappingId"] = json!("discovery");
    f["plan"]["expectations"][0]["subject"] = f["environment"]["links"][1]["from"].clone();
    assert_eq!(before["mappings"][0]["diagnostics"][0]["code"], "proposal");
    assert_eq!(outcome(&run(&f), "realize")["status"], "unverified");
    let mut reviewed = f["environment"]["links"][0].clone();
    reviewed["from"] = f["environment"]["links"][1]["from"].clone();
    reviewed["id"] = json!("accepted");
    f["environment"]["links"]
        .as_array_mut()
        .unwrap()
        .push(reviewed);
    f["plan"]["mappings"][1]["candidateIds"] = json!(["accepted", "guess"]);
    assert_eq!(outcome(&run(&f), "realize")["status"], "satisfied");
}

#[test]
fn invalid_candidates_are_diagnostic_and_cannot_be_used_as_evidence() {
    for (path, value, code) in [
        (
            "/plan/mappings/0/candidateIds",
            json!([]),
            "missing-mapping",
        ),
        (
            "/plan/mappings/0/candidateIds",
            json!(["absent"]),
            "missing-link",
        ),
        (
            "/plan/mappings/0/candidateIds",
            json!(["delivery", "delivery"]),
            "duplicate-link",
        ),
        (
            "/plan/mappings/0/targetWorkspaceId",
            json!("checks"),
            "wrong-workspace",
        ),
        (
            "/environment/links/0/kind",
            json!("similar-name"),
            "unsupported-link",
        ),
        (
            "/environment/links/0/qualification/method",
            json!("unknown"),
            "unsupported-method",
        ),
        (
            "/environment/links/0/qualification/reviewId",
            Value::Null,
            "unapproved-link",
        ),
        (
            "/environment/links/0/qualification/targetRevision",
            json!("old"),
            "stale-link",
        ),
        (
            "/environment/links/0/qualification/sourceRevision",
            json!("old"),
            "stale-link",
        ),
        (
            "/environment/links/0/qualification/confidence",
            json!(2),
            "invalid-qualification",
        ),
        (
            "/environment/links/0/qualification/versionRange/before",
            json!(3),
            "stale-link",
        ),
        (
            "/environment/links/0/qualification/versionRange/min",
            json!(5),
            "unsupported-version-range",
        ),
    ] {
        let mut f = fixture();
        *f.pointer_mut(path).unwrap() = value;
        let report = run(&f);
        let mapping = &report["mappings"][1];
        assert_eq!(mapping["status"], "unverified", "{path}");
        assert_eq!(mapping["diagnostics"][0]["code"], code, "{path}");
        assert_eq!(outcome(&report, "realize")["status"], "unverified");
    }
}

#[test]
fn competing_candidates_are_ranked_without_arbitrary_tie_breaks() {
    let mut f = fixture();
    add_candidate(&mut f, "second", "engine");
    assert_eq!(
        run(&f)["mappings"][1]["diagnostics"][0]["code"],
        "duplicate-link"
    );
    f["environment"]["links"][2]["to"]["nodeId"] = json!("method");
    assert_eq!(
        run(&f)["mappings"][1]["diagnostics"][0]["code"],
        "conflicting-links"
    );
    add_candidate(&mut f, "third", "target");
    for i in [2, 3] {
        let q = &mut f["environment"]["links"][i]["qualification"];
        q["method"] = json!("convention");
        q["reviewState"] = json!("configured");
        q["configurationId"] = json!("config-1");
    }
    assert_eq!(run(&f)["mappings"][1]["selected"]["id"], "delivery");
    f["plan"]["mappings"][0]["candidateIds"] = json!(["second", "third"]);
    assert_eq!(
        run(&f)["mappings"][1]["diagnostics"][0]["code"],
        "ambiguous-links"
    );
    let q = &mut f["environment"]["links"][2]["qualification"];
    q["method"] = json!("metadata");
    q["reviewState"] = json!("validated");
    q["validationId"] = json!("validation-1");
    assert_eq!(run(&f)["mappings"][1]["selected"]["id"], "second");
    f["plan"]["mappings"][0]["candidateIds"] = json!(["third"]);
    assert_eq!(run(&f)["mappings"][1]["selected"]["id"], "third");
    f["plan"]["mappings"][0]["candidateIds"] = json!(["delivery", "third", "second"]);
    f["environment"]["links"][0]["qualification"]["targetRevision"] = json!("old");
    assert_eq!(run(&f)["mappings"][1]["status"], "unverified");
    let before = run(&f).to_string();
    for path in [
        "/environment/links",
        "/environment/inventories",
        "/environment/requirements",
        "/plan/mappings/0/candidateIds",
        "/plan/expectations",
        "/plan/mappings",
    ] {
        f.pointer_mut(path)
            .unwrap()
            .as_array_mut()
            .unwrap()
            .reverse();
    }
    assert_eq!(run(&f).to_string(), before);
}

#[test]
fn distinct_mapping_ids_preserve_many_to_many_endpoints() {
    let mut f = fixture();
    for (id, source, target) in [
        ("a", "generate", "method"),
        ("b", "extend", "engine"),
        ("c", "extend", "method"),
    ] {
        add_candidate(&mut f, id, target);
        let link = f["environment"]["links"]
            .as_array_mut()
            .unwrap()
            .last_mut()
            .unwrap();
        link["from"]["nodeId"] = json!(source);
        let mapping = json!({"id":id,"from":link["from"],"targetWorkspaceId":"implementation","candidateIds":[id]});
        f["plan"]["mappings"].as_array_mut().unwrap().push(mapping);
    }
    f["plan"]["mappings"][0]["candidateIds"] = json!(["delivery"]);
    let report = run(&f);
    assert_eq!(
        report["mappings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|m| m["status"] == "verified")
            .count(),
        4
    );
}

#[test]
fn invalid_inputs_never_yield_partial_outcomes() {
    let mut f = fixture();
    for path in [
        "/plan/expectations/0/id",
        "/plan/mappings/0/id",
        "/plan/version",
        "/plan/expectations/0/predicate/kind",
    ] {
        let mut invalid = f.clone();
        *invalid.pointer_mut(path).unwrap() = if path.ends_with("version") {
            json!(2)
        } else {
            json!(" ")
        };
        assert!(
            assess(
                &json!({"environment":invalid["environment"]}),
                &invalid["plan"]
            )
            .is_err()
        );
    }
    for (path, value) in [
        ("/plan/expectations/0/id", json!("test")),
        ("/plan/mappings/0/id", json!("discovery")),
        (
            "/plan/expectations/0/predicate",
            json!({"kind":"required-realization","unknownConstraint":true}),
        ),
        ("/plan/expectations/0/predicate", json!({"kind":"unknown"})),
    ] {
        let mut invalid = f.clone();
        *invalid.pointer_mut(path).unwrap() = value;
        assert!(
            assess(
                &json!({"environment":invalid["environment"]}),
                &invalid["plan"]
            )
            .is_err(),
            "{path}"
        );
    }
    f["environment"]["links"][0]["to"]["nodeId"] = json!("removed");
    let invalid = run(&f);
    assert_eq!(invalid["status"], "invalid");
    assert_eq!(invalid["diagnostics"][0]["code"], "unknown-node");
    assert!(invalid.get("outcomes").is_none());
}

#[test]
fn existing_migration_proof_preserves_coverage_without_claiming_compliance() {
    let mut f: Value = serde_json::from_str(include_str!("fixtures/core-migration.json")).unwrap();
    assert_eq!(assess_subject(&f).unwrap()["status"], "covered");
    let mut plan = fixture()["plan"].clone();
    let link = &mut f["environment"]["links"][0];
    link["qualification"] = json!({"method":"explicit","reviewState":"approved","reviewId":"review-7","confidence":1,"algorithmVersion":"1","sourceRevision":"plan-3","targetRevision":"commit-7"});
    plan["mappings"] = json!([{"id":"delivery","from":link["from"],"targetWorkspaceId":"code","candidateIds":["delivery"]}]);
    plan["expectations"] = json!([{
        "id":"quality","version":"2","authority":"authoritative","approvalState":"approved",
        "source":{"sourceId":"design","revision":"plan-3","reference":"plan/core"},
        "subject":link["from"],"mappingId":"delivery","targetWorkspaceId":"code",
        "environmentId":"core-migration","diagnosticRef":"quality/tests",
        "predicate":{"kind":"required-evidence","evidenceType":"test-report"},
        "evidence":{"requirementId":"tests","reference":{"workspaceId":"ci","nodeId":"run-42"},
                    "sourceId":"github-actions","revision":"run-42","evidenceId":"result","capabilityId":"tests","version":"1"}
    }]);
    assert_eq!(
        assess(&f, &plan).unwrap()["outcomes"][0]["status"],
        "unverified"
    );
    let meta =
        &mut f["environment"]["inventories"][1]["workspace"]["nodes"][1]["evidence"][0]["metadata"];
    meta["environmentId"] = json!("core-migration");
    meta["subject"] = json!({"workspaceId":"code","nodeId":"core"});
    meta["status"] = json!("complete");
    assert_eq!(
        assess(&f, &plan).unwrap()["outcomes"][0]["status"],
        "violated"
    );
}
