mod common;
use anarchitects_governance_bitol::{
    Artifact, Field, Snapshot, assess_compatibility, assess_references,
};
use common::*;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

const FIELD: Field = Field {
    contract_id: "orchard-harvest",
    object: "harvest",
    property: "kilograms",
};

fn data<'a>(report: &'a Value, id: &str) -> &'a Value {
    let extension = &report["assessments"][0]["assessment"]["extensions"][id];
    assert_eq!(extension["extensionId"], id);
    assert_eq!(extension["contractVersion"], "1");
    let data = &extension["data"];
    assert_eq!(data["coverage"], "partial");
    assert_eq!(data["assessedAt"], AS_OF);
    assert_eq!(
        data["validator"],
        json!({"id":"anarchitects-governance-bitol","version":env!("CARGO_PKG_VERSION")})
    );
    data
}

fn changed<'a>(original: Artifact<'a>, bytes: &'a [u8], digest: &'a str) -> Artifact<'a> {
    Artifact {
        bytes,
        sha256: digest,
        ..original
    }
}

#[test]
fn the_port_version_is_independent_of_the_contract_pin() {
    let pins = BTreeMap::from([(FIELD.contract_id, "2.0.1")]);
    let report = assess_references(&snapshot(&[PRODUCT, CONTRACT]), &pins, AS_OF).unwrap();
    let reversed = assess_references(&snapshot(&[CONTRACT, PRODUCT]), &pins, AS_OF).unwrap();
    assert_eq!(
        serde_json::to_vec(&report).unwrap(),
        serde_json::to_vec(&reversed).unwrap()
    );
    assert_eq!(report["status"], "covered");
    let check = data(&report, "bitol:references");
    println!("{check:#}");
    assert_eq!(check["policy"], "exact-output-contract@1.0.0");
    assert_eq!(
        check["results"],
        json!([{
            "nodeId":"odps:orchard-yield","port":{"name":"harvest","version":"1.0.0"},
            "contractId":"orchard-harvest","contractNodeId":"odcs:orchard-harvest",
            "expectedVersion":"2.0.1","actualVersion":"2.0.1","outcome":"passed","code":"resolved"
        }])
    );
    let team = &report["assessments"][0]["assessment"]["extensions"]["bitol:artifact"]["data"];
    assert_eq!(team["results"][1]["outcome"], "failed");
    for (node, artifact) in [("nodeId", PRODUCT), ("contractNodeId", CONTRACT)] {
        let subject = team["results"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["nodeId"] == check["results"][0][node])
            .unwrap();
        assert_eq!(subject["subject"]["sha256"], artifact.sha256);
    }
}

#[test]
fn dangling_wrong_version_and_unknown_are_distinct() {
    let inputs = [PRODUCT, CONTRACT];
    for (artifacts, pins, outcome, code) in [
        (
            &inputs[..1],
            BTreeMap::from([(FIELD.contract_id, "2.0.1")]),
            "failed",
            "dangling-contract",
        ),
        (
            &inputs[..],
            BTreeMap::from([(FIELD.contract_id, "1.0.0")]),
            "failed",
            "version-mismatch",
        ),
        (
            &inputs[..],
            BTreeMap::new(),
            "unverified",
            "missing-version-pin",
        ),
    ] {
        let report = assess_references(&snapshot(artifacts), &pins, AS_OF).unwrap();
        let result = &data(&report, "bitol:references")["results"][0];
        assert_eq!(result["outcome"], outcome);
        assert_eq!(result["code"], code);
        assert_eq!(
            result["expectedVersion"],
            json!(pins.get(FIELD.contract_id))
        );
    }
    assert!(
        assess_references(
            &snapshot(&inputs),
            &BTreeMap::from([(FIELD.contract_id, "^2")]),
            AS_OF
        )
        .is_err()
    );
}

#[test]
fn port_keys_are_unique_and_diagnostics_are_ordered() {
    let mut doc: Value = serde_json::from_slice(PRODUCT.bytes).unwrap();
    let pins = BTreeMap::from([(FIELD.contract_id, "2.0.1")]);
    let run = |doc: &Value| {
        let bytes = serde_json::to_vec(doc).unwrap();
        let digest = format!("{:x}", Sha256::digest(&bytes));
        assess_references(
            &snapshot(&[changed(PRODUCT, &bytes, &digest), CONTRACT]),
            &pins,
            AS_OF,
        )
    };
    doc["outputPorts"] = json!([{"name":"z","contractId":"absent"}, {"name":"a"}]);
    let report = run(&doc).unwrap();
    let results = &data(&report, "bitol:references")["results"];
    assert_eq!(results[0]["code"], "missing-contract-id");
    assert_eq!(results[1]["code"], "dangling-contract");
    doc["outputPorts"][1]["name"] = json!("z");
    assert!(run(&doc).unwrap_err().contains("duplicate"));
    doc["outputPorts"] = json!([]);
    assert_eq!(
        data(&run(&doc).unwrap(), "bitol:references")["results"][0]["outcome"],
        "unverified"
    );
}

fn compare(doc: &Value) -> Result<Value, String> {
    let bytes = serde_json::to_vec(doc).unwrap();
    let digest = format!("{:x}", Sha256::digest(&bytes));
    let inputs = [changed(CONTRACT, &bytes, &digest)];
    let next = Snapshot {
        revision: "snapshot-6",
        ..snapshot(&inputs)
    };
    assess_compatibility(&snapshot(&[CONTRACT]), &next, &FIELD, AS_OF)
}

#[test]
fn one_scalar_obligation_has_revision_bound_diagnostics() {
    let mut doc: Value = serde_json::from_slice(CONTRACT.bytes).unwrap();
    doc["version"] = json!("2.1.0");
    doc["schema"][0]["properties"]
        .as_array_mut()
        .unwrap()
        .push(json!({"name":"orchard","logicalType":"string"}));
    for (ty, outcome, code) in [
        ("number", "compatible", "type-retained"),
        ("string", "incompatible", "type-changed"),
        ("object", "unsupported", "unsupported-type"),
    ] {
        doc["schema"][0]["properties"][0]["logicalType"] = json!(ty);
        let report = compare(&doc).unwrap();
        assert_eq!(report, compare(&doc).unwrap());
        let check = data(&report, "bitol:compatibility");
        println!("{check:#}");
        assert_eq!(check["policy"], "retain-scalar-field@1.0.0");
        let result = &check["results"][0];
        assert_eq!(
            result["field"],
            json!({"object":"harvest","property":"kilograms"})
        );
        assert_eq!(result["outcome"], outcome);
        assert_eq!(result["code"], code);
        assert_eq!(result["previousDeclaration"]["logicalType"], "number");
        assert_eq!(result["currentDeclaration"]["logicalType"], ty);
        let old = &result["baseline"]["subject"];
        assert_eq!(old["revision"], "snapshot-5");
        assert_eq!(old["sha256"], CONTRACT.sha256);
        assert_eq!(old["methodPack"]["version"], CONTRACT.pack_version);
        let new = &result["candidate"];
        assert_eq!(new["revision"], "snapshot-6");
        assert_eq!(new["version"], "2.1.0");
        assert_eq!(
            new["sha256"],
            format!("{:x}", Sha256::digest(serde_json::to_vec(&doc).unwrap()))
        );
    }
}

#[test]
fn missing_evidence_is_not_a_proven_removal() {
    let mut doc: Value = serde_json::from_slice(CONTRACT.bytes).unwrap();
    for (properties, outcome) in [
        (json!([]), "incompatible"),
        (Value::Null, "unverified"),
        (json!([{"name":"kilograms"}]), "unverified"),
    ] {
        doc["schema"][0]["properties"] = properties;
        let result = compare(&doc).unwrap();
        assert_eq!(
            data(&result, "bitol:compatibility")["results"][0]["outcome"],
            outcome
        );
    }
    doc["schema"][0]["properties"] = json!([{"name":"kilograms"}, {"name":"kilograms"}]);
    assert!(compare(&doc).unwrap_err().contains("Ambiguous"));
    doc["schema"][0]["properties"] = json!([{"name":" "}]);
    assert!(compare(&doc).unwrap_err().contains("Blank"));
}

#[test]
fn missing_baseline_cannot_establish_compatibility() {
    let base = snapshot(&[CONTRACT]);
    let candidate = Snapshot {
        revision: "snapshot-6",
        ..snapshot(&[CONTRACT])
    };
    let other = Field {
        property: "other",
        ..FIELD
    };
    let report = assess_compatibility(&base, &candidate, &other, AS_OF).unwrap();
    let result = &data(&report, "bitol:compatibility")["results"][0];
    assert_eq!(result["outcome"], "unverified");
    assert_eq!(result["code"], "incomplete-baseline");
}

#[test]
fn duplicate_port_fields_are_rejected_only_when_projected() {
    let doc = String::from_utf8(PRODUCT.bytes.to_vec())
        .unwrap()
        .replace(r#""contractId":"#, r#""contractId":"spoof","contractId":"#);
    let digest = format!("{:x}", Sha256::digest(doc.as_bytes()));
    let inputs = [changed(PRODUCT, doc.as_bytes(), &digest), CONTRACT];
    let source = snapshot(&inputs);
    assert!(anarchitects_governance_bitol::assess(&source, AS_OF).is_ok());
    let error = assess_references(&source, &BTreeMap::new(), AS_OF).unwrap_err();
    assert!(error.contains("duplicate field"));
}

#[test]
fn refuse_unrelated_or_untrusted_comparisons() {
    let base = snapshot(&[CONTRACT]);
    let run = |next: &Snapshot| assess_compatibility(&base, next, &FIELD, AS_OF);
    assert!(run(&base).is_err());
    let mut next = Snapshot {
        revision: "snapshot-6",
        ..snapshot(&[CONTRACT])
    };
    next.source_id = "other";
    assert!(run(&next).is_err());
    next.source_id = "catalog";
    next.artifacts = &[PRODUCT];
    assert!(run(&next).is_err());
    let stale = [Artifact {
        sha256: PRODUCT.sha256,
        ..CONTRACT
    }];
    next.artifacts = &stale;
    assert!(run(&next).unwrap_err().contains("SHA-256"));
    let other = [Artifact {
        pack_version: "0.2.0",
        ..CONTRACT
    }];
    next.artifacts = &other;
    let report = run(&next).unwrap();
    assert_eq!(
        data(&report, "bitol:compatibility")["results"][0]["code"],
        "different-method-packs"
    );
}

#[test]
fn declarations_require_independent_pins_and_observations() {
    use anarchitects_governance_bitol::assess_dependencies;
    let check = |id: Value, declared: Value, pin: Option<&str>, available: bool| {
        let mut doc: Value = serde_json::from_slice(PRODUCT.bytes).unwrap();
        doc["outputPorts"][0]["contractId"] = id;
        doc["outputPorts"][0]["version"] = declared;
        let bytes = serde_json::to_vec(&doc).unwrap();
        let digest = format!("{:x}", Sha256::digest(&bytes));
        let product = changed(PRODUCT, &bytes, &digest);
        let mut items = vec![product];
        if available {
            items.push(CONTRACT);
        }
        let pins = pin.into_iter().map(|p| (FIELD.contract_id, p)).collect();
        let report = assess_dependencies(&snapshot(&items), &pins, AS_OF).unwrap();
        items.reverse();
        assert_eq!(
            report,
            assess_dependencies(&snapshot(&items), &pins, AS_OF).unwrap()
        );
        data(&report, "bitol:dependencies")["results"][0].clone()
    };
    let id = json!(FIELD.contract_id);
    let pin = Some("2.0.1");
    let row = check(id.clone(), json!("1.0.0"), pin, true);
    assert_eq!(row["declaredVersion"], "1.0.0");
    assert_eq!(row["expectedVersion"], "2.0.1");
    assert_eq!(row["actualVersion"], "2.0.1");
    assert_eq!(row["code"], "declaration-pin-mismatch");
    assert_eq!(
        check(Value::Null, json!("1.0.0"), pin, true)["code"],
        "missing-contract-id"
    );
    assert_eq!(
        check(id.clone(), Value::Null, pin, true)["code"],
        "missing-declared-version"
    );
    for (required, available, code) in [
        (pin, true, "resolved"),
        (pin, false, "dangling-contract"),
        (None, true, "missing-version-pin"),
        (None, false, "external-contract-unverified"),
    ] {
        let row = check(id.clone(), json!("2.0.1"), required, available);
        assert_eq!(row["code"], code);
        assert_eq!(row["outcome"] == "passed", code == "resolved");
    }
    assert_eq!(
        check(id, json!("2.0.0"), Some("2.0.0"), true)["code"],
        "version-mismatch"
    );
}

#[test]
fn output_dependencies_require_one_matching_input_on_that_product() {
    use anarchitects_governance_bitol::assess_dependencies;
    let mut doc: Value = serde_json::from_slice(PRODUCT.bytes).unwrap();
    let dep = json!({"id":FIELD.contract_id,"version":"2.0.1"});
    doc["outputPorts"][0]["inputContracts"] = json!([dep]);
    let run = |value: &Value| {
        let bytes = serde_json::to_vec(value).unwrap();
        let digest = format!("{:x}", Sha256::digest(&bytes));
        let items = [changed(PRODUCT, &bytes, &digest), CONTRACT];
        let report = assess_dependencies(
            &snapshot(&items),
            &BTreeMap::from([(FIELD.contract_id, "2.0.1")]),
            AS_OF,
        )?;
        Ok::<_, String>(
            data(&report, "bitol:dependencies")["results"]
                .as_array()
                .unwrap()
                .last()
                .unwrap()
                .clone(),
        )
    };
    assert_eq!(run(&doc).unwrap()["code"], "missing-input-port");
    doc["inputPorts"] =
        json!([{"id":"in","name":"orders","contractId":FIELD.contract_id,"version":"2.0.1"}]);
    let result = run(&doc).unwrap();
    assert_eq!(result["inputPort"]["id"], "in");
    assert_eq!(result["code"], "resolved");
    doc["inputPorts"].as_array_mut().unwrap().push(
        json!({"id":"other","name":"another","contractId":FIELD.contract_id,"version":"2.0.1"}),
    );
    assert_eq!(run(&doc).unwrap()["code"], "ambiguous-input-port");
    doc["inputPorts"][1]["id"] = json!("in");
    assert!(run(&doc).is_err());
}
