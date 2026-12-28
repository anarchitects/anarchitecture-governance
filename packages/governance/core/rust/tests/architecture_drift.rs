use anarchitects_governance_core::architecture::{
    ArchitectureSnapshot, baseline_snapshot, compare_baselines, reconcile,
};
use serde_json::{Value, json};

fn fixture() -> Value {
    let mut f: Value = serde_json::from_str(include_str!("fixtures/generation.json")).unwrap();
    f["context"] = json!({
        "baseline":{"id":"engine-policy","revision":"policy-3","approvalId":"review-7",
                    "environmentId":"generation","ruleVersion":"1"},
        "extensions":{"observer":"1.0"}
    });
    f
}

fn next(f: &Value) -> Value {
    let mut copy = f.clone();
    copy["environment"]["asOf"] = json!("2026-01-03T00:00:00Z");
    copy
}

fn capture(f: &Value) -> ArchitectureSnapshot {
    baseline_snapshot(
        &json!({"environment":f["environment"]}),
        &f["plan"],
        &f["context"],
    )
    .unwrap()
}

fn compare(b: &Value, c: &Value) -> Value {
    compare_baselines(&capture(b), &capture(c)).unwrap()
}

fn changes(report: &Value) -> &[Value] {
    report["changes"].as_array().unwrap()
}

fn find<'a>(report: &'a Value, kind: &str, id: &str) -> &'a Value {
    changes(report)
        .iter()
        .find(|row| {
            row["kind"] == kind
                && row["reference"]
                    .as_object()
                    .unwrap()
                    .values()
                    .any(|v| v == id)
        })
        .unwrap_or_else(|| panic!("Missing {kind}/{id}: {}", report["changes"]))
}

fn implementation(f: &mut Value) -> &mut Value {
    &mut f["environment"]["inventories"][1]["workspace"]
}

fn evidence(f: &mut Value) -> &mut Value {
    &mut f["environment"]["inventories"][2]["workspace"]["nodes"][0]["evidence"]
}

#[test]
fn round_trip_preserves_reconciliation_and_ignores_elapsed_time_and_set_order() {
    let b = fixture();
    let snap = capture(&b);
    let bytes = serde_json::to_vec(&snap).unwrap();
    let restored: ArchitectureSnapshot = serde_json::from_slice(&bytes).unwrap();
    let mut report = json!(restored)["report"].take();
    report.as_object_mut().unwrap().remove("environment");
    assert_eq!(
        report,
        reconcile(&json!({"environment":b["environment"]}), &b["plan"]).unwrap()
    );
    assert_eq!(
        compare_baselines(&snap, &restored).unwrap()["status"],
        "unchanged"
    );
    let mut c = b.clone();
    for path in [
        "/plan/expectations",
        "/plan/mappings",
        "/environment/links",
        "/environment/requirements",
        "/environment/inventories/1/workspace/relations",
        "/environment/inventories/1/workspace/nodes",
        "/environment/inventories",
    ] {
        c.pointer_mut(path)
            .unwrap()
            .as_array_mut()
            .unwrap()
            .reverse();
    }
    assert_eq!(serde_json::to_vec(&capture(&c)).unwrap(), bytes);
    let compared = compare(&b, &next(&c));
    assert_eq!(compared["status"], "unchanged");
    assert!(changes(&compared).is_empty());
}

#[test]
fn configured_extension_becomes_a_proven_boundary_breach_with_direct_impact() {
    let mut b = fixture();
    implementation(&mut b)["relations"]
        .as_array_mut()
        .unwrap()
        .push(json!({
            "id":"uses-engine","kind":"dependency","sourceNodeId":"target","targetNodeId":"engine"
        }));
    let mut c = next(&b);
    implementation(&mut c)["relations"][2]["kind"] = json!("dependency");
    c["environment"]["inventories"][1]["revision"] = json!("build-10");
    c["environment"]["links"][0]["qualification"]["targetRevision"] = json!("build-10");
    for item in evidence(&mut c).as_array_mut().unwrap() {
        item["metadata"]["revision"] = json!("build-10");
    }
    let report = compare(&b, &c);
    assert_eq!(report["status"], "changed");
    let edge = find(&report, "relation", "method-pack");
    assert_eq!(edge["domain"], "implementation");
    assert_eq!(
        edge["reference"],
        json!({"workspaceId":"implementation","relationId":"method-pack"})
    );
    assert_eq!(edge["before"]["source"]["revision"], "build-9");
    assert_eq!(edge["after"]["source"]["revision"], "build-10");
    assert_eq!(
        edge["after"]["impact"]["consumers"][0]["relationId"],
        "uses-engine"
    );
    assert_eq!(
        edge["after"]["impact"]["expectations"][0]["subject"]["nodeId"],
        "generate"
    );
    let check = find(&report, "outcome", "method-boundary");
    assert_eq!(check["transition"], "unexpected-dependency");
    assert_eq!(
        check["after"]["value"]["relations"][0]["relationId"],
        "method-pack"
    );
    assert!(
        !changes(&report)
            .iter()
            .any(|d| d["kind"] == "node" || d["domain"] == "intent")
    );
    c["environment"]["inventories"]
        .as_array_mut()
        .unwrap()
        .reverse();
    assert_eq!(compare(&b, &c).to_string(), report.to_string());
}

#[test]
fn approval_and_future_migration_are_distinct_from_implementation_changes() {
    let b = fixture();
    let mut c = next(&b);
    c["context"]["baseline"]["revision"] = json!("policy-4");
    c["context"]["baseline"]["approvalId"] = json!("review-8");
    c["environment"]["inventories"][0]["revision"] = json!("design-5");
    c["environment"]["links"][0]["qualification"]["sourceRevision"] = json!("design-5");
    for e in c["plan"]["expectations"].as_array_mut().unwrap() {
        e["source"]["revision"] = json!("design-5");
    }
    let check = &mut c["plan"]["expectations"][0];
    check["version"] = json!("2");
    check["effectiveFrom"] = json!("2026-02-01T00:00:00Z");
    let report = compare(&b, &c);
    let intent = find(&report, "expectation", "realize");
    assert_eq!(intent["domain"], "intent");
    assert_eq!(intent["after"]["value"]["source"]["revision"], "design-5");
    assert_eq!(
        intent["after"]["value"]["effectiveFrom"],
        "2026-02-01T00:00:00Z"
    );
    let planned = find(&report, "outcome", "realize");
    assert_eq!(planned["transition"], "planned");
    assert_eq!(planned["after"]["value"]["status"], "not-applicable");
    assert!(
        !changes(&report)
            .iter()
            .any(|r| r["domain"] == "implementation")
    );
    let mut due = c.clone();
    due["environment"]["asOf"] = json!("2026-02-01T00:00:00Z");
    let effective = compare(&c, &due);
    assert_eq!(
        find(&effective, "outcome", "realize")["transition"],
        "effective"
    );
    assert_eq!(
        find(&effective, "outcome", "realize")["after"]["value"]["status"],
        "satisfied"
    );
}

#[test]
fn withdrawn_mapping_does_not_remove_or_condemn_an_implementation() {
    let b = fixture();
    let mut c = next(&b);
    c["environment"]["links"][0]["revision"] = json!("decision-3");
    c["environment"]["links"][0]["qualification"]["reviewState"] = json!("proposed");
    let report = compare(&b, &c);
    assert_eq!(report["status"], "incomplete");
    assert_eq!(
        find(&report, "link", "delivery")["after"]["value"]["revision"],
        "decision-3"
    );
    assert_eq!(
        find(&report, "mapping", "generator")["after"]["value"]["status"],
        "unverified"
    );
    let check = find(&report, "outcome", "realize");
    assert_eq!(check["transition"], "lost-verification");
    assert_eq!(check["after"]["value"]["category"], "traceability-gap");
    assert!(
        !changes(&report)
            .iter()
            .any(|r| r["domain"] == "implementation")
    );
}

#[test]
fn evidence_disappearance_expiry_and_failed_retrieval_do_not_prove_a_violation() {
    let mut b = fixture();
    b["plan"]["expectations"][4]["evidence"]["maxAgeSeconds"] = json!(86400);
    evidence(&mut b)[1]["metadata"]["observedAt"] = json!("2026-01-01T00:00:00Z");
    let expired = compare(&b, &next(&b));
    assert_eq!(expired["status"], "incomplete");
    assert_eq!(
        find(&expired, "outcome", "test")["after"]["value"]["category"],
        "stale-evidence"
    );
    let mut c = next(&b);
    evidence(&mut c).as_array_mut().unwrap().pop();
    let missing = compare(&b, &c);
    let item = find(&missing, "evidence", "result");
    assert_eq!(item["change"], "removed");
    assert_eq!(
        item["reference"],
        json!({"workspaceId":"checks","nodeId":"run","evidenceId":"result"})
    );
    assert_eq!(item["before"]["source"]["revision"], "run-12");
    let lost = find(&missing, "outcome", "test");
    assert_eq!(lost["transition"], "lost-verification");
    assert_eq!(lost["after"]["value"]["category"], "missing-evidence");
    for status in ["inaccessible", "error", "unknown"] {
        let mut bad = next(&b);
        evidence(&mut bad)[1]["metadata"]["status"] = json!(status);
        let report = compare(&b, &bad);
        assert_eq!(report["status"], "incomplete");
        assert_eq!(
            find(&report, "outcome", "test")["after"]["value"]["status"],
            "unverified"
        );
        assert_eq!(compare(&bad, &bad)["status"], "incomplete");
    }
    let mut failed = next(&b);
    failed["context"]["failures"] = json!({"observer":"permission-denied"});
    failed["environment"]
        .as_object_mut()
        .unwrap()
        .remove("inventories");
    let unknown = compare(&b, &failed);
    assert_eq!(unknown["status"], "incomplete");
    assert_eq!(
        unknown["current"]["context"]["failures"]["observer"],
        "permission-denied"
    );
    assert!(changes(&unknown).is_empty());
    assert_eq!(compare(&failed, &failed)["status"], "incomplete");
}

#[test]
fn newly_approved_boundary_is_not_a_new_implementation_edge() {
    let b = fixture();
    let mut c = next(&b);
    let e = &mut c["plan"]["expectations"][1];
    e["version"] = json!("1.3");
    e["predicate"]["target"]["nodeId"] = json!("extension");
    let report = compare(&b, &c);
    assert_eq!(
        find(&report, "expectation", "method-boundary")["after"]["value"]["version"],
        "1.3"
    );
    let outcome = find(&report, "outcome", "method-boundary");
    assert_eq!(
        outcome["after"]["value"]["category"],
        "forbidden-dependency"
    );
    assert_ne!(outcome["transition"], "unexpected-dependency");
    assert!(
        !changes(&report)
            .iter()
            .any(|d| d["domain"] == "implementation")
    );
}

#[test]
fn additions_and_removals_are_qualified_and_do_not_invent_obligations() {
    let b = fixture();
    let mut c = next(&b);
    let w = implementation(&mut c);
    w["nodes"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"run","kind":"component"}));
    w["relations"].as_array_mut().unwrap().push(json!({
        "id":"uses","sourceNodeId":"run","targetNodeId":"engine","kind":"dependency"
    }));
    let added = compare(&b, &c);
    let node = find(&added, "node", "run");
    assert_eq!(node["change"], "added");
    assert_eq!(node["reference"]["workspaceId"], "implementation");
    assert!(node["before"].is_null());
    assert_eq!(changes(&added).len(), 2);
    let mut restored = b.clone();
    restored["environment"]["asOf"] = json!("2026-01-04T00:00:00Z");
    let removed = compare(&c, &restored);
    assert_eq!(find(&removed, "node", "run")["change"], "removed");
    assert_eq!(find(&removed, "relation", "uses")["change"], "removed");
    assert_eq!(
        removed["current"]["coverage"]["outcomes"],
        json!({"satisfied":5})
    );
}

#[test]
fn profile_and_extension_pins_bound_local_comparison_and_coverage() {
    let mut b = fixture();
    let sample: Value =
        serde_json::from_str(include_str!("fixtures/composed-assessment.json")).unwrap();
    b["environment"]["inventories"][1]["profile"] =
        sample["environment"]["inventories"][1]["profile"].clone();
    assert_eq!(compare(&b, &next(&b))["status"], "unchanged");
    let mut c = next(&b);
    implementation(&mut c)["nodes"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"worker","kind":"component","name":"Worker"}));
    let local = compare(&b, &c);
    assert_eq!(
        local["localComparisons"][0]["workspaceId"],
        "implementation"
    );
    assert!(local["localComparisons"][0]["comparison"]["newViolations"].is_array());
    c["environment"]["inventories"][1]["profile"]["ownership"]["required"] = json!(false);
    c["context"]["extensions"]["observer"] = json!("1.1");
    c["environment"]["inventories"][2]["workspace"]["capabilities"][1]["version"] = json!("2");
    let report = compare(&b, &c);
    assert_eq!(report["status"], "incomplete");
    assert_eq!(report["localComparisons"], json!([]));
    assert_eq!(
        find(&report, "extensions", "generation")["after"]["value"]["observer"],
        "1.1"
    );
    assert_eq!(
        find(&report, "profile", "implementation")["domain"],
        "policy"
    );
    assert_eq!(
        find(&report, "capability", "tests")["after"]["value"]["version"],
        "2"
    );
    assert_eq!(report["current"]["coverage"]["capability"]["unverified"], 1);
    assert_eq!(
        find(&report, "outcome", "test")["transition"],
        "lost-verification"
    );
}

#[test]
fn rejects_mismatched_scope_pins_invalid_composition_and_truncated_snapshots() {
    let b = fixture();
    let snapshot = capture(&b);
    let mut c = next(&b);
    assert!(compare_baselines(&capture(&c), &snapshot).is_err());
    let attempt = |f: &Value| {
        baseline_snapshot(
            &json!({"environment":f["environment"]}),
            &f["plan"],
            &f["context"],
        )
    };
    for (field, value) in [
        ("approvalId", " "),
        ("environmentId", "other"),
        ("ruleVersion", "9"),
    ] {
        let mut bad = b.clone();
        bad["context"]["baseline"][field] = json!(value);
        assert!(attempt(&bad).is_err());
    }
    let mut broken = json!(snapshot);
    broken["report"]["sources"] = json!([]);
    assert!(compare_baselines(&snapshot, &serde_json::from_value(broken).unwrap()).is_err());
    c["environment"]["id"] = json!("other");
    c["context"]["baseline"]["environmentId"] = json!("other");
    assert!(compare_baselines(&snapshot, &capture(&c)).is_err());
    c["environment"]["links"][0]["from"]["nodeId"] = json!("unknown");
    assert!(attempt(&c).is_err());
}

#[test]
fn failure_to_read_a_capability_cannot_prove_its_observations_disappeared() {
    let b = fixture();
    let mut c = next(&b);
    evidence(&mut c).as_array_mut().unwrap().pop();
    c["environment"]["inventories"][2]["workspace"]["capabilities"][1]["status"] =
        json!("inaccessible");
    let report = compare(&b, &c);
    assert_eq!(report["status"], "incomplete");
    assert_eq!(find(&report, "evidence", "result")["change"], "unknown");
    assert_eq!(
        find(&report, "outcome", "test")["after"]["value"]["diagnostic"],
        "inaccessible-capability"
    );
}
