use anarchitects_governance_architecture::{Review, mapping::evaluate, project_decision};
use serde_json::{Value, json};

fn decision() -> Value {
    serde_json::from_str(include_str!("fixtures/decision.json")).unwrap()
}

fn review() -> Review {
    Review {
        workspace_id: "intent".into(),
        source_id: "design".into(),
        revision: "design-4".into(),
        source_kind: "adr".into(),
        state: "approved".into(),
        approval_id: "ADR-7".into(),
        authority: "intended".into(),
    }
}

fn rules() -> Value {
    serde_json::from_str(include_str!("fixtures/mappings.json")).unwrap()
}

fn generation(inventory: Value) -> Value {
    let mut f: Value = serde_json::from_str(include_str!(
        "../../core/rust/tests/fixtures/generation.json"
    ))
    .unwrap();
    f["environment"]["inventories"][0] = inventory;
    f["environment"]["links"] = json!([]);
    f
}

fn reconciled(inventory: Value) -> Value {
    let f = generation(inventory);
    let expectations = f["plan"]["expectations"].as_array().unwrap();
    let report = anarchitects_governance_architecture::mapping::reconcile(
        &f["environment"],
        &rules(),
        expectations,
    )
    .unwrap();
    assert_eq!(report["coverage"]["outcomes"]["satisfied"], 5);
    assert_eq!(report["coverage"]["verification"]["verified"], 5);
    report
}

fn check(f: &Value, rules: &Value) -> Value {
    evaluate(
        &f["environment"],
        rules,
        f["plan"]["expectations"].as_array().unwrap(),
    )
    .unwrap()
}

#[test]
fn decision_supplies_approved_intent_to_existing_generation_expectations() {
    let mut source = decision();
    let inventory = project_decision(&source, &review()).unwrap();
    assert_eq!(inventory["workspace"]["metadata"]["approvalId"], "ADR-7");
    assert_eq!(
        inventory["workspace"]["capabilities"][0]["status"],
        "available"
    );
    assert_eq!(inventory["workspace"]["nodes"][0]["authority"], "intended");
    source["elements"].as_array_mut().unwrap().reverse();
    assert_eq!(
        project_decision(&source, &review()).unwrap().to_string(),
        inventory.to_string()
    );
    reconciled(inventory.clone());
    let report = check(&generation(inventory), &rules());
    assert_eq!(report["outcomes"].as_array().unwrap().len(), 5);
    assert_eq!(report["findings"], json!([]));
}

#[test]
fn no_implicit_approval_or_identity_repair() {
    for (state, code) in [
        ("draft", "draft-source"),
        ("obsolete", "obsolete-source"),
        ("unknown", "unapproved-source"),
    ] {
        let r = Review {
            state: state.into(),
            ..review()
        };
        assert_eq!(project_decision(&decision(), &r).unwrap_err().code, code);
    }
    for (field, value, code) in [
        ("/revision", json!("old"), "stale-source"),
        ("/version", json!(2), "unsupported-source"),
        ("/id", json!("different"), "wrong-source"),
        ("/elements/0/id", json!("port"), "ambiguous-identity"),
        ("/elements/0/kind", json!("unmapped"), "unsupported-type"),
        (
            "/relationships/0/to",
            json!("port"),
            "incompatible-relationship",
        ),
        ("/elements/0/name", json!(" "), "invalid-source"),
    ] {
        let mut d = decision();
        *d.pointer_mut(field).unwrap() = value;
        assert_eq!(project_decision(&d, &review()).unwrap_err().code, code);
    }
    let r = Review {
        authority: "discovered".into(),
        ..review()
    };
    assert_eq!(
        project_decision(&decision(), &r).unwrap_err().code,
        "unapproved-source"
    );
}

#[test]
fn unreviewed_inference_and_stale_or_misdirected_links_cannot_prove_compliance() {
    let f = generation(project_decision(&decision(), &review()).unwrap());
    for (field, value, code) in [
        ("/sourceRevision", json!("design-3"), "stale-link"),
        ("/targetRevision", json!("old"), "stale-link"),
        ("/targetWorkspaceId", json!("other"), "wrong-workspace"),
        ("/candidates", json!([]), "missing-mapping"),
        (
            "/candidates/0/selector",
            json!({"kind":"inferred","to":{"workspaceId":"implementation","nodeId":"engine"}}),
            "proposal",
        ),
    ] {
        let mut r = rules();
        *r["mappings"][0].pointer_mut(field).unwrap() = value;
        let result = check(&f, &r);
        assert_eq!(result["mappings"][0]["diagnostics"][0]["code"], code);
        assert!(
            result["outcomes"]
                .as_array()
                .unwrap()
                .iter()
                .all(|o| o["status"] == "unverified")
        );
    }
    let mut r = rules();
    r["mappings"][0]["candidates"][0]["selector"]["to"]["nodeId"] = json!("gone");
    let result = check(&f, &r);
    assert_eq!(result["diagnostics"][0]["code"], "unknown-node");
    assert!(result.get("outcomes").is_none());
}

#[test]
fn explicit_metadata_and_configured_links_span_nx_api_and_dbt_without_name_matching() {
    let mut legacy: Value = serde_json::from_str(include_str!(
        "../../core/rust/tests/fixtures/core-migration.json"
    ))
    .unwrap();
    let env = &mut legacy["environment"];
    let inventories = env["inventories"].as_array_mut().unwrap();
    inventories.retain(|i| matches!(i["sourceId"].as_str(), Some("nx" | "dbt")));
    inventories.push(project_decision(&decision(), &review()).unwrap());
    inventories.push(json!({"sourceId":"contract","revision":"api-2","authority":"discovered",
        "workspace":{"id":"api","name":"API","root":"api","relations":[],"nodes":[
            {"id":"core","kind":"operation","name":"Engine","metadata":{"architectureKey":"public-generation"}}
        ]}}));
    let from = json!({"workspaceId":"intent","nodeId":"generate"});
    inventories[1]["workspace"]["nodes"][0]["metadata"]["realization"] = json!({
        "from":from,"validationId":"validator-2","sourceRevision":"design-4","targetRevision":"manifest-2"
    });
    env["links"] = json!([]);
    env["requirements"] = json!([]);
    let mut r = rules();
    let template = r["mappings"][0].clone();
    r["mappings"] = json!([]);
    for (workspace, revision, authority, selector) in [
        (
            "code",
            "commit-7",
            "authoritative",
            json!({"kind":"explicit","reviewId":"R","to":{"workspaceId":"code","nodeId":"core"}}),
        ),
        (
            "data",
            "manifest-2",
            "discovered",
            json!({"kind":"metadata","validationId":"validator-2"}),
        ),
        (
            "api",
            "api-2",
            "intended",
            json!({"kind":"convention","configurationId":"C","key":"public-generation"}),
        ),
    ] {
        let mut m = template.clone();
        m["id"] = json!(workspace);
        m["targetWorkspaceId"] = json!(workspace);
        m["targetRevision"] = json!(revision);
        let c = &mut m["candidates"][0];
        c.as_object_mut().unwrap().remove("versionRange");
        c["authority"] = json!(authority);
        c["selector"] = selector;
        r["mappings"].as_array_mut().unwrap().push(m);
    }
    let result = evaluate(env, &r, &[]).unwrap();
    let selected = &result["mappings"];
    for (idx, ws, id) in [
        (0, "api", "core"),
        (1, "code", "core"),
        (2, "data", "model.shop.quality"),
    ] {
        assert_eq!(
            selected[idx]["selected"]["to"],
            json!({"workspaceId":ws,"nodeId":id})
        );
        assert_eq!(selected[idx]["selected"]["from"], from);
    }
    env["inventories"][0]["workspace"]["nodes"][0]["name"] = json!("Completely renamed");
    env["inventories"].as_array_mut().unwrap().reverse();
    r["mappings"].as_array_mut().unwrap().reverse();
    assert_eq!(
        result.to_string(),
        evaluate(env, &r, &[]).unwrap().to_string()
    );
    env["inventories"][2]["workspace"]["nodes"][0]["metadata"]["realization"]["sourceRevision"] =
        json!("old");
    assert_eq!(evaluate(env, &r, &[]).unwrap_err().code, "stale-metadata");
    env["inventories"][2]["workspace"]["nodes"][0]["metadata"]["realization"]["sourceRevision"] =
        json!("design-4");
    let nodes = env["inventories"][0]["workspace"]["nodes"]
        .as_array_mut()
        .unwrap();
    let mut another = nodes[0].clone();
    another["id"] = json!("second");
    nodes.push(another);
    let ambiguous = evaluate(env, &r, &[]).unwrap();
    assert_eq!(
        ambiguous["mappings"][0]["diagnostics"][0]["code"],
        "ambiguous-links"
    );
    env["inventories"][0]["workspace"]["nodes"][0]["metadata"] = json!({});
    env["inventories"][0]["workspace"]["nodes"][1]["metadata"] = json!({});
    assert_eq!(
        evaluate(env, &r, &[]).unwrap()["mappings"][0]["diagnostics"][0]["code"],
        "missing-mapping"
    );
}

#[test]
fn renamed_targets_keep_reviewed_ids_and_many_to_many_links_remain_separate() {
    let mut f = generation(project_decision(&decision(), &review()).unwrap());
    let mut r = rules();
    let mut original = r["mappings"][0].clone();
    original["candidates"][0]
        .as_object_mut()
        .unwrap()
        .remove("versionRange");
    for (id, source, target) in [
        ("second", "generate", "method"),
        ("third", "engine", "engine"),
        ("fourth", "engine", "method"),
    ] {
        let mut rule = original.clone();
        rule["id"] = json!(id);
        rule["from"]["nodeId"] = json!(source);
        rule["candidates"][0]["selector"]["to"]["nodeId"] = json!(target);
        r["mappings"].as_array_mut().unwrap().push(rule);
    }
    let before = check(&f, &r);
    let node = &mut f["environment"]["inventories"][1]["workspace"]["nodes"][0];
    r["mappings"][0]["candidates"][0]["selector"]["previousName"] = node["name"].clone();
    node["name"] = json!("New engine name");
    let after = check(&f, &r);
    assert_eq!(after["outcomes"], before["outcomes"]);
    let selected = after["mappings"].as_array().unwrap();
    assert_eq!(selected.len(), 4);
    assert!(selected.iter().all(|m| m["status"] == "verified"));
    let generator = selected.iter().find(|m| m["id"] == "generator").unwrap();
    assert_eq!(
        generator["selected"]["diagnostics"][0]["code"],
        "target-renamed"
    );
}

#[test]
fn independent_reviewed_bindings_must_agree_within_each_mapping() {
    let f = generation(project_decision(&decision(), &review()).unwrap());
    let mut r = rules();
    let candidates = r["mappings"][0]["candidates"].as_array_mut().unwrap();
    let mut second = candidates[0].clone();
    second["id"] = json!("other");
    second.as_object_mut().unwrap().remove("versionRange");
    second["selector"]["to"]["nodeId"] = json!("target");
    candidates.push(second);
    let conflict = check(&f, &r);
    assert_eq!(
        conflict["mappings"][0]["diagnostics"][0]["code"],
        "conflicting-links"
    );
    r["mappings"][0]["candidates"][1]["selector"]["to"]["nodeId"] = json!("engine");
    assert_eq!(
        check(&f, &r)["mappings"][0]["diagnostics"][0]["code"],
        "duplicate-link"
    );
}

#[cfg(feature = "modeling")]
#[path = "projection/modeling.rs"]
mod modeling;
