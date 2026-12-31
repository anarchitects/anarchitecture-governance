//! A checkout consumer of the public Bitol and Modeling Core APIs.
#[path = "../../tests/common/mod.rs"]
mod fixtures;
mod interchange;
mod modeling;
mod packs;
mod published;

use anarchitects_governance_bitol::{
    Artifact, Field, Snapshot, assess_compatibility, assess_dependencies, assess_references,
};
use fixtures::{AS_OF, CONTRACT, PRODUCT, snapshot};
use serde_json::{Value, json};
use std::collections::BTreeMap;

const ADDED: Artifact = Artifact {
    bytes: include_bytes!("../../tests/fixtures/added-field.json"),
    sha256: "28e6d70a5390d90afcac0bf78b66aca00a8045ca4a6bd99ed6ef0c96f6ea0c48",
    ..CONTRACT
};
const CHANGED: Artifact = Artifact {
    bytes: include_bytes!("../../tests/fixtures/changed-type.json"),
    sha256: "376e05e35e1bb85bebecb0d17c94cd93f7f4ad313cd83063a3fb0f9bde380bc6",
    ..CONTRACT
};
const FIELD: Field = Field {
    contract_id: "orchard-harvest",
    object: "harvest",
    property: "kilograms",
};

fn extension<'a>(report: &'a Value, id: &str) -> Result<&'a Value, String> {
    let envelope = &report["assessments"][0]["assessment"]["extensions"][id];
    if envelope["extensionId"] != id || envelope["contractVersion"] != "1" {
        return Err(format!("Expected {id} contract version 1"));
    }
    Ok(&envelope["data"])
}

fn scenario(
    catalog: &Snapshot<'_>,
    required_version: &str,
    baseline: Option<&Snapshot<'_>>,
) -> Result<Value, Box<dyn std::error::Error>> {
    let pins = BTreeMap::from([(FIELD.contract_id, required_version)]);
    let report = assess_references(catalog, &pins, AS_OF)?;
    let declarations = assess_dependencies(catalog, &pins, AS_OF)?;
    let artifacts = extension(&report, "bitol:artifact")?;
    let references = extension(&report, "bitol:references")?;
    let mut result = json!({
        "revision":catalog.revision,
        "evidenceCoverage":report["status"],
        "structure":modeling::check(catalog, artifacts, references)?,
        "artifacts":artifacts,
        "references":references,
        "dependencies":extension(&declarations, "bitol:dependencies")?
    });
    if let Some(base) = baseline {
        let comparison = assess_compatibility(base, catalog, &FIELD, AS_OF)?;
        result["compatibility"] = extension(&comparison, "bitol:compatibility")?.clone();
    }
    Ok(result)
}

fn orchard() -> Result<Value, Box<dyn std::error::Error>> {
    let baseline = snapshot(&[PRODUCT, CONTRACT]);
    let missing = Snapshot {
        revision: "no-contract",
        ..snapshot(&[PRODUCT])
    };
    let added = Snapshot {
        revision: "added-field",
        ..snapshot(&[PRODUCT, ADDED])
    };
    let changed = Snapshot {
        revision: "changed-type",
        ..snapshot(&[PRODUCT, CHANGED])
    };

    Ok(json!({
        "workspaceId":baseline.workspace_id,
        "modelingCore":"0.0.2",
        "baseline":scenario(&baseline, "2.0.1", None)?,
        "dangling":scenario(&missing, "2.0.1", None)?,
        "addition":scenario(&added, "2.0.1", Some(&baseline))?,
        "typeChange":scenario(&changed, "3.0.0", Some(&baseline))?
    }))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [] => print_summary(&orchard()?)?,
        [arg] if arg == "--json" => println!("{:#}", orchard()?),
        [arg, dir] if arg == "--packs" => published::print_summary(&published::run(dir.as_ref())?)?,
        [arg, dir, flag] if arg == "--packs" && flag == "--json" => {
            println!("{:#}", published::run(dir.as_ref())?)
        }
        _ => return Err("Usage: orchard [--packs DIR] [--json]".into()),
    }
    Ok(())
}

fn print_summary(report: &Value) -> Result<(), &'static str> {
    println!(
        "Orchard | {} | {}.{}",
        FIELD.contract_id, FIELD.object, FIELD.property
    );
    println!(
        "Revision       Structure                Required  Actual    Reference          Compatibility"
    );
    for case in ["baseline", "dangling", "addition", "typeChange"] {
        let row = &report[case];
        let structure = &row["structure"];
        let status = if structure["valid"] == true {
            "valid"
        } else {
            structure["diagnostics"][0]["code"]
                .as_str()
                .unwrap_or("invalid")
        };
        let link = &row["references"]["results"][0];
        let field = &row["compatibility"]["results"][0];
        println!(
            "{:<14} {:<24} {:<9} {:<9} {:<18} {}",
            row["revision"].as_str().ok_or("Missing revision")?,
            status,
            link["expectedVersion"]
                .as_str()
                .ok_or("Missing version pin")?,
            link["actualVersion"].as_str().unwrap_or("missing"),
            link["code"].as_str().ok_or("Missing reference result")?,
            field["outcome"].as_str().unwrap_or("-")
        );
    }
    println!(
        "Reference checks the host pin only. ODPS declares 1.0.0, which conflicts with the pins."
    );
    println!("Synthetic profile. Use --packs DIR for published Method Pack validation.");
    Ok(())
}

#[test]
fn distinguishes_structure_version_pins_and_consumer_compatibility() {
    let report = orchard().unwrap();
    assert_eq!(report["workspaceId"], "orchard");
    let reference = |case: &str| &report[case]["references"]["results"][0];
    assert_eq!(report["baseline"]["structure"]["valid"], true);
    assert_eq!(report["baseline"]["structure"]["elements"], 2);
    assert_eq!(reference("baseline")["code"], "resolved");
    assert_eq!(
        report["baseline"]["dependencies"]["results"][0]["code"],
        "declaration-pin-mismatch"
    );
    assert_eq!(
        report["dangling"]["dependencies"]["results"][0]["code"],
        "dangling-contract"
    );
    assert_eq!(report["dangling"]["structure"]["valid"], false);
    assert_eq!(report["dangling"]["structure"]["elements"], 1);
    assert_eq!(report["dangling"]["structure"]["relationships"], 1);
    assert_eq!(
        report["dangling"]["structure"]["diagnostics"][0]["code"],
        "model.missing-reference"
    );
    assert_eq!(reference("dangling")["code"], "dangling-contract");
    assert_eq!(reference("addition")["code"], "version-mismatch");
    assert_eq!(reference("typeChange")["code"], "resolved");
    for (case, candidate, outcome, code) in [
        ("addition", ADDED, "compatible", "type-retained"),
        ("typeChange", CHANGED, "incompatible", "type-changed"),
    ] {
        assert_eq!(report[case]["structure"]["valid"], true);
        let comparison = &report[case]["compatibility"]["results"][0];
        assert_eq!(comparison["outcome"], outcome);
        assert_eq!(comparison["code"], code);
        assert_eq!(comparison["baseline"]["subject"]["sha256"], CONTRACT.sha256);
        assert_eq!(comparison["candidate"]["sha256"], candidate.sha256);
        assert_eq!(report[case]["artifacts"]["methodValidation"], "unsupported");
    }
}
