use super::*;

const FILES: &[&str] = &["--environment", "environment.json", "--plan", "plan.json"];

fn fixture() -> Case {
    let case = Case::new();
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/reconciliation");
    for entry in fs::read_dir(dir).unwrap() {
        let file = entry.unwrap();
        fs::copy(file.path(), case.0.join(file.file_name())).unwrap();
    }
    // Explicit inputs never dispatch to local discovery or a Node host.
    case.write("agov.config.json", json!({"adapter":"missing"}));
    case
}

fn edit(case: &Case, file: &str, change: impl FnOnce(&mut Value)) {
    let mut doc = serde_json::from_slice(&fs::read(case.0.join(file)).unwrap()).unwrap();
    change(&mut doc);
    case.write(file, doc);
}

fn violation(case: &Case) {
    edit(case, "implementation.json", |doc| {
        doc["relations"][2]["kind"] = json!("dependency")
    });
}

#[test]
fn conforming_and_byte_stable_across_source_and_check_order() {
    let case = fixture();
    let args = [&["reconcile"][..], FILES].concat();
    let report = case.json(&args, 0);
    assert_eq!(report["version"], 1);
    assert_eq!(report["baseline"]["revision"], "policy-3");
    assert_eq!(report["ruleVersion"], "1");
    assert_eq!(report["coverage"]["outcomes"], json!({"satisfied":2}));
    assert_eq!(report["findings"], json!([]));
    assert_eq!(report["outcomes"][0]["linkId"], "delivery");
    assert_eq!(
        report["outcomes"][0]["observation"]["metadata"]["revision"],
        "build-9"
    );
    assert_eq!(report["sources"][0]["revision"], "run-12");
    let render = || {
        let mut bytes = Vec::new();
        for args in [
            &["reconcile"][..],
            &["explain", "--expectation", "realize"],
            &["plan"],
        ] {
            for format in ["json", "markdown"] {
                bytes.push(
                    case.run(&[args, FILES, &["--format", format]].concat(), 0)
                        .stdout,
                );
            }
        }
        bytes
    };
    let before = render();
    edit(&case, "environment.json", |doc| {
        doc["sources"].as_array_mut().unwrap().reverse()
    });
    edit(&case, "plan.json", |doc| {
        doc["expectations"].as_array_mut().unwrap().reverse()
    });
    edit(&case, "implementation.json", |doc| {
        doc["relations"].as_array_mut().unwrap().reverse()
    });
    assert_eq!(render(), before);
}

#[test]
fn violation_is_traceable_and_plan_advisory_even_when_not_gated() {
    let case = fixture();
    violation(&case);
    let args = [&["plan"][..], FILES].concat();
    let report = case.json(&args, 1);
    let finding = &report["findings"][0];
    assert_eq!(finding["category"], "forbidden-dependency");
    assert_eq!(
        finding["relations"][0],
        json!({"workspaceId":"implementation","relationId":"method-pack"})
    );
    let recommendation = &report["recommendations"][0];
    assert_eq!(recommendation["findingId"], finding["id"]);
    assert_eq!(recommendation["executed"], false);
    assert_eq!(recommendation["suggestion"], finding["hint"]);
    let advisory = case.json(&[&args[..], &["--fail-on", "unverified"]].concat(), 0);
    assert_eq!(advisory["gate"]["hasViolation"], true);
    assert_eq!(advisory["findings"], report["findings"]);
    let focused = case.json(
        &[&["explain", "--expectation", "realize"][..], FILES].concat(),
        1,
    );
    assert_eq!(focused["outcomes"].as_array().unwrap().len(), 1);
    assert_eq!(focused["outcomes"][0]["status"], "satisfied");
    assert_eq!(focused["gate"], report["gate"]);
    edit(&case, "plan.json", |doc| {
        doc["expectations"][1]["diagnosticRef"] = json!("a|b\n![link](file)<img>")
    });
    let output = case.run(
        &[
            &args[..],
            &["--format", "markdown", "--output", "review.md"],
        ]
        .concat(),
        1,
    );
    assert!(output.stdout.is_empty());
    let text = fs::read_to_string(case.0.join("review.md")).unwrap();
    for fragment in [
        "No actions were executed",
        "method-pack",
        "run-12",
        "architecture/realize",
        r"a\|b !\[link](file)&lt;img>",
    ] {
        assert!(text.contains(fragment), "{text}");
    }
}

#[test]
fn unresolved_and_stale_evidence_are_independent_of_proven_violations() {
    let case = fixture();
    let args = [&["reconcile"][..], FILES].concat();
    edit(&case, "plan.json", |p| {
        p["mappings"][0]["candidateIds"] = json!([])
    });
    let unresolved = case.json(&args, 4);
    assert_eq!(
        unresolved["findings"][0]["mappingDiagnostics"][0]["code"],
        "missing-mapping"
    );
    assert_eq!(unresolved["gate"]["hasViolation"], false);
    edit(&case, "plan.json", |p| {
        p["mappings"][0]["candidateIds"] = json!(["delivery"])
    });
    edit(&case, "checks.json", |d| {
        d["nodes"][0]["evidence"][0]["metadata"]["revision"] = json!("build-8")
    });
    let stale = case.json(&[&args[..], &["--fail-on", "violation"]].concat(), 0);
    assert_eq!(stale["findings"][0]["category"], "stale-evidence");
    assert_eq!(stale["gate"]["incomplete"], true);
    let stale_plan = case.json(PLAN, 4);
    assert_eq!(
        stale_plan["remediation"]["proposals"][0]["intervention"],
        "evidence-collection"
    );
    assert_eq!(case.json(&args, 4)["findings"], stale["findings"]);

    let mixed = fixture();
    violation(&mixed);
    edit(&mixed, "plan.json", |p| {
        p["expectations"][0]["mappingId"] = json!("unresolved")
    });
    for (mode, exit) in [
        ("none", 0),
        ("both", 1),
        ("unverified", 4),
        ("violation", 1),
    ] {
        let report = mixed.json(&[&args[..], &["--fail-on", mode]].concat(), exit);
        assert_eq!(
            report["coverage"]["outcomes"],
            json!({"violated":1,"unverified":1})
        );
        assert_eq!(report["gate"]["exitCode"], exit);
        assert_eq!(report["success"], exit == 0);
    }
}

#[test]
fn inaccessible_or_failed_producer_is_never_an_advisory_pass() {
    let case = fixture();
    let args = [&["reconcile", "--fail-on", "none"][..], FILES].concat();
    for (status, diagnostic) in [
        ("inaccessible", "inaccessible-evidence"),
        ("error", "retrieval-error"),
    ] {
        edit(&case, "checks.json", |d| {
            d["nodes"][0]["evidence"][0]["metadata"]["status"] = json!(status)
        });
        let report = case.json(&args, 3);
        assert_eq!(report["gate"]["status"], "source-error");
        assert_eq!(report["findings"][0]["diagnostic"], diagnostic);
    }
    fs::remove_file(case.0.join("checks.json")).unwrap();
    let error = case.error(&args, 3);
    assert_eq!(error["code"], "agov.cli.workspace_load_failed");
    assert_eq!(error["details"]["sourceId"], "observer");
}

#[test]
fn explicit_inputs_baseline_pins_and_profiles_fail_closed() {
    let case = fixture();
    for args in [
        &["reconcile", "--adapter", "dbt"][..],
        &["plan", "--format", "sarif"],
        &["explain"],
        &["explain", "--expectation", "absent"],
        &["reconcile", "--fail-on", "bad"],
        &["plan", "--fail-on", "none", "--fail-on", "both"],
    ] {
        case.error(&[args, FILES].concat(), 2);
    }
    case.error(&["reconcile"], 2);
    for (key, value) in [
        ("environmentId", "other"),
        ("ruleVersion", "latest"),
        ("approvalId", " "),
    ] {
        let invalid = fixture();
        edit(&invalid, "plan.json", |p| p["baseline"][key] = json!(value));
        invalid.error(&[&["plan"][..], FILES].concat(), 2);
    }
    let args = [&["reconcile"][..], FILES].concat();
    edit(&case, "environment.json", |e| {
        e["profiles"] = json!({"implementation":profile(true)})
    });
    assert_eq!(
        case.json(&args, 0)["localSnapshots"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    edit(&case, "environment.json", |e| {
        e["profiles"]["implementation"] = json!(null)
    });
    assert_eq!(case.error(&args, 2)["code"], "agov.cli.invalid_profile");
    edit(&case, "environment.json", |e| {
        e["profiles"] = json!({});
        e["links"][0]["to"]["workspaceId"] = json!("unknown");
    });
    assert!(case.error(&args, 2)["details"].is_array());
}

#[test]
fn partial_waived_and_out_of_scope_have_distinct_gate_effects() {
    let case = fixture();
    let args = [&["reconcile"][..], FILES].concat();
    edit(&case, "plan.json", |p| {
        p["expectations"][0]["predicate"] =
            json!({"kind":"required-evidence","evidenceType":"implementation-scan"});
    });
    edit(&case, "checks.json", |d| {
        d["nodes"][0]["evidence"][0]["metadata"]["conclusion"] = json!("partial")
    });
    assert_eq!(case.json(&args, 4)["findings"][0]["status"], "partial");
    edit(&case, "plan.json", |p| {
        p["expectations"][0]["waiver"] = json!({"id":"exception-1","expiresAt":"2026-03-01T00:00:00Z","authority":"authoritative"});
    });
    let waived = case.json(&args, 0);
    assert_eq!(waived["findings"][0]["status"], "waived");
    assert_eq!(waived["findings"][0]["baseStatus"], "partial");
    edit(&case, "plan.json", |p| {
        for item in p["expectations"].as_array_mut().unwrap() {
            item["effectiveFrom"] = json!("2026-02-01T00:00:00Z");
        }
    });
    let future = case.json(&args, 4);
    assert_eq!(future["coverage"]["outcomes"], json!({"not-applicable":2}));
    assert_eq!(future["gate"]["hasApplicableChecks"], false);
    edit(&case, "plan.json", |p| p["expectations"] = json!([]));
    case.error(&args, 2);
}

const PLAN: &[&str] = &[
    "plan",
    "--environment",
    "environment.json",
    "--plan",
    "plan.json",
];
const REVIEW: &[&str] = &["--remediation-context", "review.json"];

fn context(report: &Value) -> Value {
    json!({"version":1,"baseline":report["baseline"],"sources":report["sources"],"annotations":{}})
}

#[test]
fn three_findings_yield_one_reviewed_upstream_action_and_one_verification() {
    let case = fixture();
    violation(&case);
    edit(&case, "plan.json", |p| {
        for (name, decision) in [
            ("independent-providers", "ADR-8"),
            ("portable-engine", "ADR-9"),
        ] {
            let mut check = p["expectations"][1].clone();
            check["id"] = json!(name);
            check["source"]["reference"] = json!(decision);
            check["diagnosticRef"] = json!(name);
            p["expectations"].as_array_mut().unwrap().push(check);
        }
    });
    let report = case.json(PLAN, 1);
    let mut notes = context(&report);
    let id = report["findings"][0]["id"].as_str().unwrap();
    notes["annotations"][id] = json!({
        "reference":"review-8","owner":"@engine-team","impact":["pack-loaders"],"weight":4,
        "action":{"location":{"repository":"example/engine","path":"src/load.rs","workspaceId":"implementation"},
                  "criticality":"business-critical","severity":"high","effort":"two days","confidence":0.8,
                  "review":"release-deployment"}
    });
    case.write("review.json", notes);
    let args = [PLAN, REVIEW].concat();
    let result = case.json(&args, 1);
    for key in ["findings", "gate", "coverage", "recommendations"] {
        assert_eq!(report[key], result[key]);
    }
    let plan = &result["remediation"];
    let [proposal] = plan["proposals"].as_array().unwrap().as_slice() else {
        panic!("{plan}")
    };
    assert_eq!(proposal["intervention"], "implementation");
    assert_eq!(
        proposal["hypothesis"]["relation"]["relationId"],
        "method-pack"
    );
    assert!(proposal["hypothesis"]["confidence"].is_null());
    assert_eq!(proposal["owner"], "@engine-team");
    assert_eq!(proposal["impact"], json!(["pack-loaders"]));
    assert_eq!(proposal["discovery"], json!([]));
    let location = &plan["annotations"][id]["action"]["location"];
    assert_eq!(location["revision"], "build-9");
    assert_eq!(location["sourceId"], "inventory");
    assert_eq!(proposal["findingIds"].as_array().unwrap().len(), 3);
    assert_eq!(plan["steps"].as_array().unwrap().len(), 2);
    assert_eq!(
        plan["steps"][0],
        json!({"kind":"review","proposalIds":[proposal["id"]]})
    );
    assert_eq!(plan["steps"][1]["kind"], "verify");
    assert_eq!(plan["steps"][1]["findingIds"], proposal["findingIds"]);
    let draft = [&args[..], &["--format", "github"]].concat();
    let before = case.run(&draft, 1).stdout;
    let text = std::str::from_utf8(&before).unwrap();
    for word in [
        "Advisory issue draft",
        "Hypothesis",
        "review-8",
        "example/engine",
        "src/load.rs",
        "build-9",
        "business-critical",
        "two days",
        "release-deployment",
        "verify",
        "ADR-9",
    ] {
        assert!(text.contains(word), "{word} missing from {text}");
    }
    assert!(!text.contains("@engine-team"));
    edit(&case, "review.json", |d| {
        d["sources"].as_array_mut().unwrap().reverse()
    });
    edit(&case, "plan.json", |p| {
        p["expectations"].as_array_mut().unwrap().reverse()
    });
    assert_eq!(case.json(&args, 1), result);
    assert_eq!(case.run(&draft, 1).stdout, before);
}

#[test]
fn obsolete_intent_is_a_decision_review_and_incomplete_context_stays_unknown() {
    let case = fixture();
    violation(&case);
    let report = case.json(PLAN, 1);
    let mut notes = context(&report);
    let id = report["findings"][0]["id"].as_str().unwrap();
    notes["annotations"][id] = json!({"reference":"ADR-12","architectureReview":"Supersedes ADR-7",
        "action":{"location":{"repository":"example/design","path":"decisions/12.md","workspaceId":"intent"}}});
    case.write("review.json", notes);
    let args = [PLAN, REVIEW].concat();
    let result = case.json(&args, 1);
    let p = &result["remediation"]["proposals"][0];
    assert_eq!(p["intervention"], "architecture-review");
    assert_eq!(p["unknowns"], json!(["cause", "owner", "impact"]));
    assert_eq!(p["discovery"].as_array().unwrap().len(), 2);
    assert!(p["owner"].is_null() && p["weight"].is_null() && p["hypothesis"].is_null());
    assert!(p.get("effort").is_none() && p.get("priority").is_none());
    assert_eq!(result["findings"], report["findings"]);
    let output = case.run(
        &[&args[..], &["--format", "github", "--output", "draft.md"]].concat(),
        1,
    );
    assert!(output.stdout.is_empty());
    let body = fs::read_to_string(case.0.join("draft.md")).unwrap();
    assert!(
        body.contains("architecture-review")
            && body.contains("design-4")
            && body.contains("ADR-12")
    );
    assert!(!body.contains("redirecting"));
    edit(&case, "plan.json", |p| {
        p["mappings"][0]["candidateIds"] = json!([])
    });
    let mapping = case.json(PLAN, 4);
    assert_eq!(
        mapping["remediation"]["proposals"][0]["intervention"],
        "mapping-review"
    );
    assert_eq!(
        mapping["remediation"]["proposals"][0]["discovery"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
}

#[test]
fn missing_weights_constraints_and_cycles_keep_core_ordering_and_gate() {
    let case = fixture();
    violation(&case);
    edit(&case, "plan.json", |p| {
        p["expectations"][0]["mappingId"] = json!("unresolved")
    });
    let report = case.json(PLAN, 1);
    assert_eq!(
        report["remediation"]["diagnostics"][0]["code"],
        "ambiguous-order"
    );
    let a = &report["findings"][0]["id"];
    let b = &report["findings"][1]["id"];
    let mut notes = context(&report);
    notes["annotations"][a.as_str().unwrap()] = json!({"reference":"board-1","weight":1});
    notes["annotations"][b.as_str().unwrap()] = json!({"reference":"board-2","weight":4});
    case.write("review.json", notes.clone());
    let weighted = case.json(&[PLAN, REVIEW].concat(), 1);
    assert_eq!(
        weighted["remediation"]["steps"][1]["findingIds"],
        json!([b])
    );
    notes["constraints"] = json!([{"before":a,"after":b,"reason":"Check isolation first"}]);
    case.write("review.json", notes);
    let args = [PLAN, REVIEW].concat();
    let ordered = case.json(&args, 1);
    assert_eq!(ordered["remediation"]["steps"][1]["findingIds"], json!([a]));
    assert_eq!(ordered["remediation"]["steps"][3]["findingIds"], json!([b]));
    edit(&case, "review.json", |d| {
        d["constraints"]
            .as_array_mut()
            .unwrap()
            .push(json!({"before":b,"after":a,"reason":"Reverse"}))
    });
    let cycle = case.json(&args, 1);
    assert_eq!(cycle["gate"], report["gate"]);
    assert_eq!(cycle["remediation"]["diagnostics"][0]["code"], "cycle");
    assert_eq!(cycle["remediation"]["steps"], json!([]));
    let draft = case.run(&[&args[..], &["--format", "github"]].concat(), 1);
    assert!(String::from_utf8(draft.stdout).unwrap().contains("cycle"));
}

#[test]
fn intervention_context_is_explicit_scoped_and_never_approves_exceptions() {
    let case = fixture();
    violation(&case);
    let args = [PLAN, REVIEW].concat();
    case.error(&args, 3);
    case.error(&[&["reconcile"][..], FILES, REVIEW].concat(), 2);
    case.error(
        &[&["reconcile"][..], FILES, &["--format", "github"]].concat(),
        2,
    );
    let report = case.json(PLAN, 1);
    let id = report["findings"][0]["id"].as_str().unwrap();
    let mut notes = context(&report);
    notes["annotations"][id] = json!({"reference":"ticket","action":{"review":"exception-review"}});
    case.write("review.json", notes.clone());
    let reviewed = case.json(&args, 1);
    assert_eq!(reviewed["findings"], report["findings"]);
    let review = &reviewed["remediation"]["proposals"][0]["reviews"][0];
    assert_eq!(review["kind"], "exception-review");
    assert_eq!(review["executed"], false);
    assert_eq!(review["findingId"], id);
    assert_eq!(
        reviewed["remediation"]["annotations"][id]["action"]["review"],
        "exception-review"
    );
    for action in [
        json!({"review":"approved"}),
        json!({"confidence":1.1}),
        json!({"priority":"P1"}),
        json!({"location":{"repository":"org/repo","path":"../private","workspaceId":"implementation"}}),
        json!({"location":{"repository":"org/repo","path":"source","workspaceId":"checks"}}),
    ] {
        let mut bad = notes.clone();
        bad["annotations"][id]["action"] = action;
        case.write("review.json", bad);
        case.error(&args, 2);
    }
    for path in ["/sources/0/revision", "/baseline/revision", "/version"] {
        let mut bad = notes.clone();
        *bad.pointer_mut(path).unwrap() = json!("wrong");
        case.write("review.json", bad);
        case.error(&args, 2);
    }
    case.write("review.json", notes);
    edit(
        &case,
        "plan.json",
        |p| {
            p["expectations"][1]["waiver"] = json!({"id":"waiver","expiresAt":"2026-03-01T00:00:00Z","authority":"authoritative"})
        },
    );
    assert_eq!(case.json(PLAN, 0)["remediation"]["proposals"], json!([]));
    case.error(&args, 2);
}
