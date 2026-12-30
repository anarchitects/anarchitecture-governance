use anarchitects_governance_bitol::{Artifact, Snapshot, assess};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const CONTRACT: Artifact = Artifact {
    bytes: include_bytes!("fixtures/contract.json"),
    sha256: "a1b48ea0ef66191a0659bd61ee66027d3f806c2b66a1f2dadafd0fc009917249",
    pack_id: "example.orchard.contract",
    pack_version: "0.1.0",
    pack_contract_version: "1",
};
const PRODUCT: Artifact = Artifact {
    bytes: include_bytes!("fixtures/product.json"),
    sha256: "51e7eb3297d031ce25fc5515822a2e390c5c5212b5a54ff5ffa6ed2c0cdf17d7",
    pack_id: "example.orchard.product",
    pack_version: "0.2.0",
    pack_contract_version: "1",
};
const AS_OF: &str = "2026-12-29T13:00:00Z";

fn snapshot<'a>(artifacts: &'a [Artifact<'a>]) -> Snapshot<'a> {
    Snapshot {
        workspace_id: "orchard",
        source_id: "catalog",
        revision: "snapshot-5",
        observed_at: "2026-12-29T12:15:00Z",
        artifacts,
    }
}

fn validation(report: &Value) -> &Value {
    &report["assessments"][0]["assessment"]["extensions"]["bitol:artifact"]["data"]
}

#[test]
fn covered_documents_have_independent_policy_outcomes_and_partial_validation() {
    let report = assess(&snapshot(&[PRODUCT, CONTRACT]), AS_OF).unwrap();
    assert_eq!(
        report,
        assess(&snapshot(&[CONTRACT, PRODUCT]), AS_OF).unwrap()
    );
    assert_eq!(report["status"], "covered");
    let assessment = &report["assessments"][0]["assessment"];
    let workspace = &report["environment"]["inventories"][0]["workspace"];
    assert_eq!(assessment["workspace"], *workspace);
    assert_eq!(workspace["id"], "orchard");
    let data = validation(&report);
    println!("{}", serde_json::to_string_pretty(data).unwrap());
    assert_eq!(data["policy"], "declared-team@1.0.0");
    assert_eq!(data["policy"], assessment["profile"]);
    assert_eq!(
        data["validator"],
        json!({"id":"anarchitects-governance-core","version":"0.0.3"})
    );
    assert_eq!(data["rulePack"], json!({"id":"core","version":"0.0.3"}));
    assert_eq!(data["ruleId"], "ownership-presence");
    assert_eq!(data["assessedAt"], AS_OF);
    assert_eq!(data["scope"], "team.name");
    assert_eq!(data["coverage"], "partial");
    assert_eq!(data["methodValidation"], "unsupported");
    assert_eq!(data["schemaValidation"], "unsupported");

    let results = data["results"].as_array().unwrap();
    assert_eq!(results.len(), 2);
    for (index, pin) in [CONTRACT, PRODUCT].iter().enumerate() {
        let node = &workspace["nodes"][index];
        let result = &results[index];
        let subject = &result["subject"];
        assert_eq!(subject, &node["extensions"]["bitol:artifact"]["data"]);
        assert_eq!(subject["sourceId"], "catalog");
        assert_eq!(subject["revision"], "snapshot-5");
        assert_eq!(subject["sha256"], pin.sha256);
        assert_eq!(
            subject["methodPack"],
            json!({
                "id":pin.pack_id, "version":pin.pack_version, "contractVersion":"1"
            })
        );
        assert_eq!(result["nodeId"], node["id"]);
        assert_eq!(result["evidenceId"], format!("sha256:{}", pin.sha256));
        let evidence = &node["evidence"][0];
        assert_eq!(evidence["id"], result["evidenceId"]);
        assert_eq!(evidence["metadata"]["observedAt"], "2026-12-29T12:15:00Z");
        assert_eq!(
            report["coverage"][index]["requirement"]["evidenceId"],
            evidence["id"]
        );
    }
    assert_eq!(results[0]["subject"]["apiVersion"], "v3.2.0");
    assert_eq!(results[0]["subject"]["version"], "2.0.1");
    assert_eq!(results[0]["outcome"], "passed");
    assert_eq!(results[1]["subject"]["apiVersion"], "v1.1.0");
    assert_eq!(results[1]["subject"]["version"], "1.4.0");
    assert_eq!(results[1]["outcome"], "failed");
    let findings = assessment["violations"].as_array().unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0]["reference"]["nodeId"], "odps:orchard-yield");
    assert_eq!(findings[0]["id"], results[1]["findingId"]);
}

#[test]
fn a_new_revision_cannot_replay_the_old_success() {
    let mut contract: Value = serde_json::from_slice(CONTRACT.bytes).unwrap();
    contract["team"]["name"] = json!(" ");
    contract["validation"] = json!({"outcome":"passed"});
    let bytes = serde_json::to_vec(&contract).unwrap();
    let stale = Artifact {
        bytes: &bytes,
        ..CONTRACT
    };
    assert!(
        assess(&snapshot(&[stale]), AS_OF)
            .unwrap_err()
            .contains("SHA-256")
    );
    let digest = format!("{:x}", Sha256::digest(&bytes));
    let inputs = [Artifact {
        sha256: &digest,
        ..stale
    }];
    let mut next = snapshot(&inputs);
    next.revision = "snapshot-6";
    let report = assess(&next, AS_OF).unwrap();
    let result = &validation(&report)["results"][0];
    assert_eq!(result["nodeId"], "odcs:orchard-harvest");
    assert_eq!(result["subject"]["revision"], "snapshot-6");
    assert_eq!(result["subject"]["sha256"], digest);
    assert_eq!(result["outcome"], "failed");
}

#[test]
fn reject_collisions_unsupported_sources_and_unpinned_inputs_before_assessment() {
    assert!(
        assess(&snapshot(&[CONTRACT, CONTRACT]), AS_OF)
            .unwrap_err()
            .contains("Duplicate")
    );
    assert!(assess(&snapshot(&[CONTRACT]), "2026-12-29T12:00:00Z").is_err());
    for artifact in [
        Artifact {
            pack_version: "^0.1",
            ..PRODUCT
        },
        Artifact {
            pack_contract_version: "*",
            ..PRODUCT
        },
        Artifact {
            pack_id: " ",
            ..CONTRACT
        },
    ] {
        assert!(assess(&snapshot(&[artifact]), AS_OF).is_err());
    }
    let mut doc: Value = serde_json::from_slice(PRODUCT.bytes).unwrap();
    for (key, value) in [
        ("version", json!("")),
        ("apiVersion", json!("v3.2.0")),
        ("team", json!(["team"])),
    ] {
        let original = doc[key].take();
        doc[key] = value;
        let bytes = serde_json::to_vec(&doc).unwrap();
        let digest = format!("{:x}", Sha256::digest(&bytes));
        let invalid = Artifact {
            bytes: &bytes,
            sha256: &digest,
            ..PRODUCT
        };
        assert!(
            assess(&snapshot(&[CONTRACT, invalid]), AS_OF).is_err(),
            "{key}"
        );
        doc[key] = original;
    }
}
