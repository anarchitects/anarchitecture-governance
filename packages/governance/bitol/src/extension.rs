use crate::{EXTENSION, Inventory, Snapshot, VERSION, adapter, evaluate};
use anarchitects_governance_core::CORE_BUILT_IN_RULE_PACK_ID;
use serde_json::{Value, json};
use std::collections::BTreeMap;

const POLICY: &str = "declared-team@1.0.0";
const RULE: &str = "ownership-presence";
const CORE_VERSION: &str = "0.0.3";

pub(super) fn profile() -> Value {
    json!({
        "name":POLICY, "layers":[], "allowedDomainDependencies":{},
        "ownership":{"required":true}, "metrics":{},
        "health":{"statusThresholds":{"goodMinScore":85,"warningMinScore":70}},
        "rules":{
            "domain-boundary":{"enabled":false}, "layer-boundary":{"enabled":false},
            "documentation-gap":{"enabled":false}
        }
    })
}

// Interpret only the fixed, applicable rule on the assets we just projected.
// The policy outcome and coverage of the source document are independent.
pub(super) fn attribute(assessment: &mut Value, as_of: &str) -> Result<(), String> {
    let nodes = assessment["workspace"]["nodes"]
        .as_array()
        .ok_or("Missing assessed nodes")?;
    let violations = assessment["violations"]
        .as_array()
        .ok_or("Missing policy results")?;
    let mut results = Vec::new();
    for node in nodes {
        let finding = violations
            .iter()
            .find(|v| v["ruleId"] == RULE && v["reference"]["nodeId"] == node["id"]);
        results.push(json!({
            "nodeId":node["id"], "subject":node["extensions"][EXTENSION]["data"],
            "evidenceId":node["evidence"][0]["id"],
            "outcome":if finding.is_some() {"failed"} else {"passed"},
            "findingId":finding.map(|v| &v["id"])
        }));
    }
    assessment["extensions"] = json!({(EXTENSION):{
        "extensionId":EXTENSION, "contractVersion":VERSION,
        "data":{
            "policy":POLICY, "ruleId":RULE,
            "rulePack":{"id":CORE_BUILT_IN_RULE_PACK_ID,"version":CORE_VERSION},
            "validator":{"id":"anarchitects-governance-core","version":CORE_VERSION},
            "assessedAt":as_of, "scope":"team.name", "coverage":"partial",
            "schemaValidation":"unsupported", "methodValidation":"unsupported",
            "results":results
        }
    }});
    Ok(())
}

impl Inventory<'_> {
    fn node(&self, key: &str) -> Option<&Value> {
        // Core orders the composed inventory by node ID in UTF-8 byte order.
        let nodes =
            self.report["environment"]["inventories"][0]["workspace"]["nodes"].as_array()?;
        let index = nodes
            .binary_search_by(|node| node["id"].as_str().cmp(&Some(key)))
            .ok()?;
        Some(&nodes[index])
    }

    fn with_results(mut self, id: &str, policy: &str, results: Vec<Value>) -> Value {
        let extension = json!({
            "extensionId":id, "contractVersion":VERSION, "data":{
                "validator":{"id":env!("CARGO_PKG_NAME"), "version":env!("CARGO_PKG_VERSION")},
                "policy":policy, "assessedAt":self.report["environment"]["asOf"],
                "coverage":"partial", "results":results
            }
        });
        self.report["assessments"][0]["assessment"]["extensions"][id] = extension;
        self.report
    }
}

fn validate_pins(pins: &BTreeMap<&str, &str>) -> Result<(), String> {
    if pins
        .iter()
        .any(|(id, v)| id.trim().is_empty() || semver::Version::parse(v).is_err())
    {
        return Err("Expected contract IDs and exact SemVer pins".into());
    }
    Ok(())
}

/// Check the host requirement only. Use assess_dependencies to also check
/// the contract version declared by an ODPS v1.1.0 port.
pub fn assess_references(
    snapshot: &Snapshot<'_>,
    pins: &BTreeMap<&str, &str>,
    as_of: &str,
) -> Result<Value, String> {
    validate_pins(pins)?;
    let inventory = evaluate(snapshot, as_of)?;
    let mut results = Vec::new();
    for (key, bytes) in &inventory.documents {
        if !key.starts_with("odps:") {
            continue;
        }
        let ports = adapter::odps::output_ports(bytes)?;
        if ports.is_empty() {
            results.push(json!({"nodeId":key, "outcome":"unverified", "code":"no-output-ports"}));
        }
        for port in ports {
            let id = port.contract_id.as_deref().filter(|s| !s.trim().is_empty());
            let pin = id.and_then(|id| pins.get(id).copied());
            let target = id.and_then(|id| inventory.node(&format!("odcs:{id}")));
            let version = target.map(|node| &node["extensions"][EXTENSION]["data"]["version"]);
            let (outcome, code) = match (id, version, pin) {
                (None, _, _) => ("failed", "missing-contract-id"),
                (_, None, _) => ("failed", "dangling-contract"),
                (_, _, None) => ("unverified", "missing-version-pin"),
                (_, Some(actual), Some(expected)) if actual != expected => {
                    ("failed", "version-mismatch")
                }
                _ => ("passed", "resolved"),
            };
            results.push(json!({
                "nodeId":key, "port":{"name":port.name, "version":port.version},
                "contractId":port.contract_id, "expectedVersion":pin,
                "contractNodeId":target.map(|node| &node["id"]), "actualVersion":version,
                "outcome":outcome, "code":code
            }));
        }
    }
    if results.is_empty() {
        return Err("Expected at least one ODPS product".into());
    }
    Ok(inventory.with_results("bitol:references", "exact-output-contract@1.0.0", results))
}

/// The host selects one required scalar declaration by exact names.
pub struct Field<'a> {
    pub contract_id: &'a str,
    pub object: &'a str,
    pub property: &'a str,
}

/// Assess one consumer obligation. A compatible result concerns only the
/// selected declaration. No semantic diff or type coercion is inferred.
pub fn assess_compatibility(
    baseline: &Snapshot<'_>,
    candidate: &Snapshot<'_>,
    field: &Field<'_>,
    as_of: &str,
) -> Result<Value, String> {
    use adapter::odcs::Declaration::*;
    if [field.contract_id, field.object, field.property]
        .iter()
        .any(|s| s.trim().is_empty())
    {
        return Err("Expected contract, object and property names".into());
    }
    if baseline.source_id != candidate.source_id || baseline.revision == candidate.revision {
        return Err("Expected distinct revisions of the same catalog".into());
    }
    let before = evaluate(baseline, as_of)?;
    let after = evaluate(candidate, as_of)?;
    let key = format!("odcs:{}", field.contract_id);
    let old = before.node(&key).ok_or("Missing baseline contract")?;
    let new = after.node(&key).ok_or("Missing candidate contract")?;
    let original = &old["extensions"][EXTENSION]["data"];
    let proposed = &new["extensions"][EXTENSION]["data"];
    let previous = adapter::odcs::declaration(before.documents[&key], field)?;
    let current = adapter::odcs::declaration(after.documents[&key], field)?;
    let (outcome, code) = if original["methodPack"] != proposed["methodPack"] {
        ("unsupported", "different-method-packs")
    } else {
        match (&previous, &current) {
            (Unsupported(_), _) | (_, Unsupported(_)) => ("unsupported", "unsupported-type"),
            (Missing | Incomplete, _) => ("unverified", "incomplete-baseline"),
            (_, Incomplete) => ("unverified", "incomplete-candidate"),
            (Scalar(_), Missing) => ("incompatible", "field-removed"),
            (Scalar(a), Scalar(b)) if a != b => ("incompatible", "type-changed"),
            (Scalar(_), Scalar(_)) => ("compatible", "type-retained"),
        }
    };
    let result = json!({
        "nodeId":key, "field":{"object":field.object,"property":field.property},
        "baseline":{"workspaceId":baseline.workspace_id,"subject":original,"evidence":old["evidence"][0]},
        "candidate":proposed, "outcome":outcome, "code":code,
        "previousDeclaration":previous, "currentDeclaration":current
    });
    Ok(after.with_results(
        "bitol:compatibility",
        "retain-scalar-field@1.0.0",
        vec![result],
    ))
}

fn resolution(
    inventory: &Inventory<'_>,
    pins: &BTreeMap<&str, &str>,
    key: &str,
    port: &adapter::odps::Port,
    relation: &str,
    id: Option<&str>,
    declared: Option<&str>,
) -> Value {
    let id = id.filter(|s| !s.trim().is_empty());
    let pin = id.and_then(|id| pins.get(id).copied());
    let target = id.and_then(|id| inventory.node(&format!("odcs:{id}")));
    let subject = target.map(|node| &node["extensions"][EXTENSION]["data"]);
    let actual = subject.and_then(|s| s["version"].as_str());
    let (outcome, code) = match (id, declared, pin, actual) {
        (None, ..) => ("failed", "missing-contract-id"),
        (_, _, Some(_), None) => ("failed", "dangling-contract"),
        (_, None, ..) => ("unverified", "missing-declared-version"),
        (_, Some(d), _, _) if d.trim().is_empty() => ("failed", "blank-declared-version"),
        (_, Some(d), Some(p), _) if d != p => ("failed", "declaration-pin-mismatch"),
        (_, Some(d), _, Some(a)) if d != a => ("failed", "version-mismatch"),
        (_, _, None, None) => ("unverified", "external-contract-unverified"),
        (_, _, None, _) => ("unverified", "missing-version-pin"),
        _ => ("passed", "resolved"),
    };
    json!({
        "nodeId": key, "relation": relation,
        "port": {"id": port.id, "name": port.name, "version": port.version},
        "contractId": id, "declaredVersion": declared, "expectedVersion": pin,
        "actualVersion": actual, "contractNodeId": target.map(|n| &n["id"]),
        "observed": subject, "outcome": outcome, "code": code
    })
}

/// Check ODPS declarations against host-selected ODCS v3.2.0 requirements
/// and observations. A pin means the host expects that artifact in this catalog.
/// A local output declaration alone cannot establish external availability.
pub fn assess_dependencies(
    snapshot: &Snapshot<'_>,
    pins: &BTreeMap<&str, &str>,
    as_of: &str,
) -> Result<Value, String> {
    validate_pins(pins)?;
    let inventory = evaluate(snapshot, as_of)?;
    let mut results = Vec::new();
    for (key, bytes) in &inventory.documents {
        if !key.starts_with("odps:") {
            continue;
        }
        let ports = adapter::odps::ports(bytes)?;
        for (kind, list) in [
            ("input", &ports.input_ports),
            ("output", &ports.output_ports),
        ] {
            for port in list {
                let check = |relation: &str, id: Option<&str>, declared: Option<&str>| {
                    resolution(&inventory, pins, key, port, relation, id, declared)
                };
                results.push(check(
                    kind,
                    port.contract_id.as_deref(),
                    port.version.as_deref(),
                ));
                if kind != "output" {
                    continue;
                }
                for dep in &port.input_contracts {
                    let mut row =
                        check("inputContracts", dep.id.as_deref(), dep.version.as_deref());
                    let mut matches = ports.input_ports.iter().filter(|input| {
                        dep.id.is_some()
                            && dep.version.is_some()
                            && input.contract_id == dep.id
                            && input.version == dep.version
                    });
                    match (matches.next(), matches.next()) {
                        (Some(input), None) => {
                            row["inputPort"] =
                                json!({"id":input.id,"name":input.name,"version":input.version})
                        }
                        (first, _) => {
                            row["outcome"] = json!("failed");
                            row["code"] = json!(if dep.id.is_none() {
                                "missing-contract-id"
                            } else if dep.version.is_none() {
                                "missing-declared-version"
                            } else if first.is_none() {
                                "missing-input-port"
                            } else {
                                "ambiguous-input-port"
                            });
                        }
                    }
                    results.push(row);
                }
            }
        }
        if ports.output_ports.is_empty() {
            results.push(json!({"nodeId":key,"outcome":"unverified","code":"no-output-ports"}));
        }
    }
    if results.is_empty() {
        return Err("Expected at least one ODPS product".into());
    }
    Ok(inventory.with_results("bitol:dependencies", "declared-contracts@1.0.0", results))
}
