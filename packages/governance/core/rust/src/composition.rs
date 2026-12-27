//! Assessment subjects spanning independently sourced workspace inventories.
//! See the crate README for the version 1 input and coverage semantics.

use crate::{
    assessment::{assessment_artifacts, graph_snapshot},
    wire::*,
};
use std::collections::BTreeMap;

/// Assess one existing workspace request or an explicit version 1 environment.
///
/// Workspace requests retain the existing artifact shape. Environment results
/// distinguish invalid identities, incomplete evidence and complete coverage.
/// Coverage alone makes no assertion about policy conformance.
pub fn assess_subject(input: &Value) -> Result<Value, EvaluationError> {
    if input.get("environment").is_none() {
        return assessment_artifacts(input);
    }
    with_environment(input, |_, report| Ok(report))
}

// Keep the validated, qualified lookup available to additional assessments.
pub(crate) fn with_environment(
    input: &Value,
    evaluate: impl FnOnce(&Index, Value) -> Result<Value, EvaluationError>,
) -> Result<Value, EvaluationError> {
    let environment = &input["environment"];
    if input.as_object().is_none_or(|o| o.len() != 1) {
        return Err(EvaluationError::invalid(
            "An environment must be the only assessment input.",
        ));
    }
    if environment["version"] != 1 {
        return Err(EvaluationError::invalid("Expected environment version 1."));
    }
    let as_of = required(environment, "asOf")?;
    chrono::DateTime::parse_from_rfc3339(as_of)
        .map_err(|_| EvaluationError::invalid("Expected asOf with an explicit UTC offset."))?;
    required(environment, "id")?;
    let inventories = array(environment, "inventories")?;
    if inventories.is_empty() {
        return Err(EvaluationError::invalid(
            "An environment requires at least one inventory.",
        ));
    }

    let mut index = Index::default();
    for inventory in inventories {
        index.insert_inventory(inventory)?;
    }
    let links = index.collection(array(environment, "links")?, "link", None);
    let requirements = index.collection(array(environment, "requirements")?, "requirement", None);
    // Never choose a winner for duplicate identities, even if the payloads match.
    if !index.errors.is_empty() {
        return Ok(index.invalid());
    }
    for (id, link) in &links {
        check_source(link)?;
        required(link, "kind")?;
        for key in ["from", "to"] {
            if let Err(code) = index.resolve(&link[key]) {
                index.errors.push(json!({
                    "code": code, "at": {"linkId": id},
                    "endpoint": key, "reference": link[key]
                }));
            }
        }
    }
    let mut coverage = Vec::new();
    for (id, requirement) in &requirements {
        let reference = &requirement["reference"];
        match index.resolve(reference) {
            Err(code) => index.errors.push(json!({
                "code": code, "at": {"requirementId": id}, "reference": reference
            })),
            Ok((workspace, record)) => {
                let gaps = workspace.gaps(record, requirement)?;
                coverage.push(json!({
                    "requirement": requirement,
                    "status": if gaps.is_empty() { "covered" } else { "unverified" },
                    "gaps": gaps
                }));
            }
        }
    }
    if !index.errors.is_empty() {
        return Ok(index.invalid());
    }

    let mut assessments = Vec::new();
    let mut members = Vec::new();
    for (id, inventory) in &index.workspaces {
        let member = inventory.ordered();
        if let Some(profile) = member.get("profile") {
            let workspace = &member["workspace"];
            let artifacts = assessment_artifacts(&json!({
                "workspace": workspace, "profile": profile, "asOf": as_of,
                "graphSnapshot": graph_snapshot(workspace, as_of)
            }))?;
            assessments.push(json!({"workspaceId": id, "assessment": artifacts["assessment"]}));
        }
        members.push(member);
    }
    let mut subject = without(environment, &["inventories", "links", "requirements"]);
    subject["inventories"] = Value::Array(members);
    subject["links"] = ordered_values(&links);
    subject["requirements"] = ordered_values(&requirements);
    let status = if coverage.is_empty() {
        "not-assessed"
    } else if coverage.iter().any(|entry| entry["status"] == "unverified") {
        "unverified"
    } else {
        "covered"
    };
    let mut result = json!({"status": status, "diagnostics": []});
    result["environment"] = subject;
    result["assessments"] = Value::Array(assessments);
    result["coverage"] = Value::Array(coverage);
    evaluate(&index, result)
}

fn required<'a>(input: &'a Value, key: &str) -> Result<&'a str, EvaluationError> {
    identifier(&input[key])
        .ok_or_else(|| EvaluationError::invalid(format!("Missing or invalid {key}.")))
}

fn identifier(value: &Value) -> Option<&str> {
    value.as_str().filter(|s| !s.trim().is_empty())
}

fn array<'a>(input: &'a Value, key: &str) -> Result<&'a [Value], EvaluationError> {
    input[key]
        .as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| EvaluationError::invalid(format!("Expected {key} array.")))
}

fn check_source(input: &Value) -> Result<(), EvaluationError> {
    for key in ["sourceId", "revision", "authority"] {
        required(input, key)?;
    }
    Ok(())
}

type Records<'a> = BTreeMap<&'a str, &'a Value>;

// Copy opaque data verbatim. Replace only the named, ID-indexed collections.
fn without(input: &Value, excluded: &[&str]) -> Value {
    let mut result = json!({});
    if let Some(fields) = input.as_object() {
        for (key, value) in fields {
            if !excluded.contains(&key.as_str()) {
                result[key] = value.clone();
            }
        }
    }
    result
}

fn ordered_values(records: &Records<'_>) -> Value {
    Value::Array(records.values().copied().cloned().collect())
}

pub(crate) struct Inventory<'a> {
    pub(crate) original: &'a Value,
    nodes: Records<'a>,
    relations: Records<'a>,
    pub(crate) capabilities: Records<'a>,
}

impl Inventory<'_> {
    fn ordered(&self) -> Value {
        let mut member = without(self.original, &["workspace"]);
        let source = &self.original["workspace"];
        let mut workspace = without(source, &["nodes", "relations", "capabilities"]);
        workspace["nodes"] = ordered_values(&self.nodes);
        workspace["relations"] = ordered_values(&self.relations);
        if source.get("capabilities").is_some() {
            workspace["capabilities"] = ordered_values(&self.capabilities);
        }
        member["workspace"] = workspace;
        member
    }

    fn gaps(
        &self,
        record: &Value,
        requirement: &Value,
    ) -> Result<Vec<&'static str>, EvaluationError> {
        let id = required(requirement, "capabilityId")?;
        let evidence = required(requirement, "evidenceId")?;
        let version = requirement
            .get("version")
            .map(|_| required(requirement, "version"))
            .transpose()?;
        let mut gaps = Vec::new();
        match self.capabilities.get(id) {
            None => gaps.push("missing-capability"),
            Some(cap) if version.is_some_and(|v| cap["version"] != v) => {
                gaps.push("version-mismatch")
            }
            _ => {}
        }
        let mut matches = list(&record["evidence"])
            .iter()
            .filter(|item| item["id"] == evidence);
        match (matches.next(), matches.next()) {
            (None, _) => gaps.push("missing-evidence"),
            (_, Some(_)) => gaps.push("ambiguous-evidence"),
            (Some(item), _) if identifier(&item["type"]).is_none() => gaps.push("invalid-evidence"),
            _ => {}
        }
        Ok(gaps)
    }
}

#[derive(Default)]
pub(crate) struct Index<'a> {
    workspaces: BTreeMap<&'a str, Inventory<'a>>,
    errors: Vec<Value>,
}

impl<'a> Index<'a> {
    fn collection(
        &mut self,
        values: &'a [Value],
        kind: &str,
        workspace: Option<&str>,
    ) -> Records<'a> {
        let mut records = Records::new();
        for record in values {
            let code = match identifier(&record["id"]) {
                None => "missing-id",
                Some(id) if records.insert(id, record).is_some() => "duplicate-id",
                Some(_) => continue,
            };
            self.errors.push(
                json!({"code": code, "kind": kind, "workspaceId": workspace, "id": record["id"]}),
            );
        }
        records
    }

    fn insert_inventory(&mut self, inventory: &'a Value) -> Result<(), EvaluationError> {
        check_source(inventory)?;
        let workspace = &inventory["workspace"];
        let Some(id) = identifier(&workspace["id"]) else {
            self.errors.push(json!({"code": "missing-id", "kind": "workspace", "sourceId": inventory["sourceId"]}));
            return Ok(());
        };
        if self.workspaces.contains_key(id) {
            self.errors
                .push(json!({"code": "duplicate-id", "kind": "workspace", "id": id}));
        }
        let nodes = self.collection(array(workspace, "nodes")?, "node", Some(id));
        let edges = array(workspace, "relations")?;
        let relations = self.collection(edges, "relation", Some(id));
        let capabilities = match workspace.get("capabilities") {
            Some(_) => self.collection(array(workspace, "capabilities")?, "capability", Some(id)),
            None => Records::new(),
        };
        for relation in edges {
            for key in ["sourceNodeId", "targetNodeId"] {
                let code = match identifier(&relation[key]) {
                    None => "missing-reference",
                    Some(node) if !nodes.contains_key(node) => "unknown-node",
                    Some(_) => continue,
                };
                self.errors.push(json!({
                    "code": code, "at": {"workspaceId": id, "relationId": relation["id"]},
                    "endpoint": key, "reference": {"workspaceId": id, "nodeId": relation[key]}
                }));
            }
        }
        self.workspaces.insert(
            id,
            Inventory {
                original: inventory,
                nodes,
                relations,
                capabilities,
            },
        );
        Ok(())
    }

    pub(crate) fn resolve(
        &self,
        reference: &Value,
    ) -> Result<(&Inventory<'a>, &'a Value), &'static str> {
        let (key, node) = match (reference.get("nodeId"), reference.get("relationId")) {
            (Some(_), Some(_)) => return Err("ambiguous-reference"),
            (Some(value), None) => (value, true),
            (None, Some(value)) => (value, false),
            _ => return Err("missing-reference"),
        };
        let local = identifier(key).ok_or("missing-reference")?;
        let Some(id) = identifier(&reference["workspaceId"]) else {
            let matches = self
                .workspaces
                .values()
                .filter(|w| {
                    if node {
                        w.nodes.contains_key(local)
                    } else {
                        w.relations.contains_key(local)
                    }
                })
                .take(2)
                .count();
            return Err(if matches > 1 {
                "ambiguous-reference"
            } else {
                "missing-workspace-id"
            });
        };
        let workspace = self.workspaces.get(id).ok_or("unknown-workspace")?;
        let record = if node {
            workspace.nodes.get(local).ok_or("unknown-node")?
        } else {
            workspace.relations.get(local).ok_or("unknown-relation")?
        };
        Ok((workspace, record))
    }

    fn invalid(self) -> Value {
        let mut diagnostics = self.errors;
        diagnostics.sort_by_cached_key(Value::to_string);
        json!({"status": "invalid", "diagnostics": diagnostics})
    }
}
