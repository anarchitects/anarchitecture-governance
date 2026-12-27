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
