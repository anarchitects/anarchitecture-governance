use super::{extension, interchange, packs::*};
use anarchitects_governance_bitol::{
    Artifact, Field, Snapshot, assess_compatibility, assess_dependencies,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;

const WHEN: &str = "2026-12-31T16:00:00Z";
const FIELD: Field = Field {
    contract_id: "orders-vendor-feed",
    object: "order_lines",
    property: "line_id",
};

struct Projection {
    bytes: Vec<u8>,
    hash: String,
    method: &'static str,
}

impl Projection {
    fn new(doc: &Value, release: &Release) -> Result<Self> {
        let bytes = serde_json::to_vec(doc)?;
        Ok(Self {
            hash: digest(&bytes),
            bytes,
            method: release.method,
        })
    }
    fn artifact(&self) -> Artifact<'_> {
        Artifact {
            bytes: &self.bytes,
            sha256: &self.hash,
            pack_id: self.method,
            pack_version: "1.0.0",
            pack_contract_version: "1",
        }
    }
}

fn catalog<'a>(revision: &'a str, artifacts: &'a [Artifact<'a>]) -> Snapshot<'a> {
    Snapshot {
        workspace_id: "orchard",
        source_id: "dispatch-examples",
        revision,
        observed_at: WHEN,
        artifacts,
    }
}

// Synthetic revisions change only the named, stable entities. Always assess
// again, then use Modeling's comparison and Governance's scalar obligation.
fn entity<'a>(snapshot: &'a mut Value, collection: &str, id: &str) -> Result<&'a mut Value> {
    snapshot["model"][collection]
        .as_array_mut()
        .and_then(|items| items.iter_mut().find(|e| e["id"] == id))
        .ok_or_else(|| format!("Missing {id}").into())
}

pub fn run(directory: &Path) -> Result<Value> {
    let cs = ODCS.load(directory)?;
    let ps = ODPS.load(directory)?;
    let order = cs.assess(&cs.example)?;
    let dispatch = ps.assess(&ps.example)?;
    let contract = interchange::contract(admitted(&order)?)?;
    let (products, links) = interchange::products(admitted(&dispatch)?)?;
    let mut documents = vec![Projection::new(&contract, &ODCS)?];
    for product in &products {
        documents.push(Projection::new(product, &ODPS)?);
    }
    let artifacts: Vec<_> = documents.iter().map(Projection::artifact).collect();
    let baseline = catalog("published", &artifacts);
    let pins = BTreeMap::from([(FIELD.contract_id, "1.0.0")]);
    let report = assess_dependencies(&baseline, &pins, WHEN)?;
    let mut revisions = Vec::new();
    for (revision, version, change) in [("1", "1.1.0", "latency"), ("2", "2.0.0", "line-type")] {
        let mut next = cs.example.clone();
        next["model"]["revision"] = json!(revision);
        entity(&mut next, "elements", FIELD.contract_id)?["properties"]["odcs:version"]["value"] =
            json!(version);
        if change == "latency" {
            entity(&mut next, "members", "delivery-delay")?["properties"]["odcs:value"]["value"] =
                json!(1);
        } else {
            let field = &mut entity(&mut next, "members", "line-key")?["properties"];
            field["odcs:logical-type"]["value"] = json!("string");
            field["odcs:physical-type"]["value"] = json!("VARCHAR(32)");
        }
        let candidate = cs.assess(&next)?;
        let revised = interchange::contract(admitted(&candidate)?)?;
        let semantic = cs.compare(&order, &candidate)?;
        let owned = Projection::new(&revised, &ODCS)?;
        let inputs = [owned.artifact()];
        let compatibility =
            assess_compatibility(&baseline, &catalog(change, &inputs), &FIELD, WHEN)?;
        revisions.push(json!({"scenario":change,"model":evidence(&candidate),
            "semanticComparison":semantic,"interchange":revised,
            "compatibility":extension(&compatibility,"bitol:compatibility")?}));
    }

    let mut renamed = ps.example.clone();
    renamed["model"]["revision"] = json!("1");
    entity(&mut renamed, "members", "orders-out")?["name"] = json!("Confirmed order lines");
    let candidate = ps.assess(&renamed)?;
    let (renamed_products, updated_links) = interchange::products(admitted(&candidate)?)?;
    let semantic = ps.compare(&dispatch, &candidate)?;
    let outcome = if links.is_empty() {
        "unverified"
    } else if updated_links == links {
        "compatible"
    } else {
        "incompatible"
    };

    let mut numeric = cs.example.clone();
    numeric["model"]["revision"] = json!("numeric-control");
    entity(&mut numeric, "members", "line-key")?["properties"]["odcs:logical-type"]["value"] =
        json!("number");
    let mut wrong_role = ps.example.clone();
    wrong_role["model"]["revision"] = json!("owner-control");
    entity(&mut wrong_role, "members", "dispatch-lead")?["properties"]["odps:role"]["value"] =
        json!("observer");

    Ok(json!({
        "workspaceId":baseline.workspace_id,"sourceId":baseline.source_id,"revision":baseline.revision,
        "runtime":{"modelingCore":"0.0.2","modelingMetamodel":"0.1.1","governanceCore":"0.0.3"},
        "coverage":{"interchange":"partial","schemaValidation":"not-run","operationalEnforcement":"not-run"},
        "odcs":{"pack":cs.provenance,"assessment":evidence(&order),"interchange":contract},
        "odps":{"pack":ps.provenance,"assessment":evidence(&dispatch),"interchange":products,"links":links},
        "evidenceCoverage":report["status"],"artifacts":extension(&report,"bitol:artifact")?,
        "dependencies":extension(&report,"bitol:dependencies")?,
        "contractRevisions":revisions,
        "productRevision":{"model":evidence(&candidate),"semanticComparison":semantic,
            "snapshotSha256":digest(&serde_json::to_vec(&renamed)?),
            "interchange":renamed_products,"links":updated_links,
            "compatibility":{"policy":"retain-input-source@1.0.0","outcome":outcome}},
        "controls":{"unsupportedNumericType":evidence(&cs.assess(&numeric)?),
                    "inconsistentOwnerRole":evidence(&ps.assess(&wrong_role)?),
                    "unregisteredRule":evidence(&ps.without_registration()?)}
    }))
}

#[test]
#[ignore = "requires both verified ZIPs in ORCHARD_PACKS"]
fn published_models_preserve_identity_and_policy_boundaries() -> Result<()> {
    let dir = std::env::var("ORCHARD_PACKS")?;
    let path = Path::new(&dir);
    let r = run(path)?;
    assert_eq!(serde_json::to_vec(&r)?, serde_json::to_vec(&run(path)?)?);
    for standard in ["odcs", "odps"] {
        let a = &r[standard]["assessment"];
        assert_eq!(a["structure"], "Valid");
        assert_eq!(a["methodValidation"], "Valid");
        assert_eq!(a["semanticCoverage"], "Complete");
    }
    let links = &r["odps"]["links"];
    assert_eq!(
        *links,
        json!([{"product":"dispatch","input":"orders-in","supplier":"sales",
        "sourceOutput":"orders-out","contract":{"id":"orders-vendor-feed","version":"1.0.0"}}])
    );
    let results = &r["dependencies"]["results"];
    assert_eq!(results[0]["code"], "resolved");
    assert_eq!(results[0]["observed"]["apiVersion"], "v3.2.0");
    assert_eq!(results[0]["observed"]["id"], FIELD.contract_id);
    assert_eq!(results[1]["contractId"], "dispatch-batches");
    assert_eq!(results[1]["declaredVersion"], "2.1.0");
    assert_eq!(results[1]["code"], "external-contract-unverified");
    assert!(results[1]["observed"].is_null());
    assert_eq!(results[2]["inputPort"]["id"], "orders-in");
    assert_eq!(results[2]["code"], "resolved");
    assert_eq!(results[3]["port"]["id"], "orders-out");
    assert_eq!(results[3]["observed"], results[0]["observed"]);
    assert_eq!(results[3]["code"], "resolved");
    for (index, outcome) in ["compatible", "incompatible"].into_iter().enumerate() {
        let rev = &r["contractRevisions"][index];
        assert_eq!(rev["semanticComparison"]["status"], "Different");
        assert_eq!(rev["compatibility"]["results"][0]["outcome"], outcome);
    }
    assert_eq!(r["productRevision"]["links"], *links);
    assert_eq!(
        r["productRevision"]["compatibility"]["outcome"],
        "compatible"
    );
    assert_eq!(
        r["productRevision"]["semanticComparison"]["changes"][0]["path"],
        json!(["members", "orders-out", "name"])
    );
    for name in ["unsupportedNumericType", "inconsistentOwnerRole"] {
        assert_eq!(r["controls"][name]["structure"], "Valid");
        assert_eq!(r["controls"][name]["methodValidation"], "Invalid");
        assert_eq!(
            r["controls"][name]["diagnostics"][0]["code"],
            "validation.scalar-value"
        );
    }
    let ps = ODPS.load(path)?;
    let mut reordered = ps.example.clone();
    reordered["model"]["members"]
        .as_array_mut()
        .unwrap()
        .reverse();
    let original = ps.assess(&ps.example)?;
    let shuffled = ps.assess(&reordered)?;
    assert_eq!(ps.compare(&original, &shuffled)?["status"], "Equivalent");
    assert_eq!(
        interchange::products(admitted(&shuffled)?)?.1,
        links.as_array().unwrap().clone()
    );
    let mut wrong = ps.example.clone();
    wrong["profile"]["selections"][0]["pack"]["contractVersion"] = json!("2");
    assert!(ps.assess(&wrong).is_err());
    let mut missing = ps.example.clone();
    entity(&mut missing, "members", "orders-in")?["properties"]["odps:source"]["value"]["id"] =
        json!("absent");
    assert!(ps.assess(&missing).is_err());
    let partial = ps.without_registration()?;
    assert_eq!(evidence(&partial)["semanticCoverage"], "Partial");
    assert!(admitted(&partial).is_err());
    Ok(())
}

pub fn print_summary(report: &Value) -> Result<()> {
    fn text(v: &Value) -> Result<&str> {
        v.as_str().ok_or_else(|| "Missing Orchard evidence".into())
    }
    for standard in ["odcs", "odps"] {
        let check = &report[standard]["assessment"];
        println!(
            "{} | structure {} | method {} | semantic coverage {}",
            standard.to_uppercase(),
            text(&check["structure"])?,
            text(&check["methodValidation"])?,
            text(&check["semanticCoverage"])?
        );
    }
    for row in report["dependencies"]["results"]
        .as_array()
        .ok_or("Missing results")?
    {
        println!(
            "{} {} {}@{} -> {}",
            text(&row["nodeId"])?,
            text(&row["relation"])?,
            text(&row["contractId"])?,
            text(&row["declaredVersion"])?,
            text(&row["code"])?
        );
    }
    for row in report["contractRevisions"]
        .as_array()
        .ok_or("Missing comparisons")?
    {
        println!(
            "{} | semantic model {} | line_id {}",
            text(&row["scenario"])?,
            text(&row["semanticComparison"]["status"])?,
            text(&row["compatibility"]["results"][0]["outcome"])?
        );
    }
    println!(
        "Port rename | input source {}",
        text(&report["productRevision"]["compatibility"]["outcome"])?
    );
    println!("Partial interchange projection. Schema and operational checks not run.");
    Ok(())
}
