//! Optional architecture integration. Hosts provide reviewed inputs and observed
//! inventories. Only Governance Core selects links and evaluates expectations.

use anarchitects_governance_core::normalize_workspace;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub mod mapping;
#[cfg(feature = "modeling")]
pub mod modeling;

/// Host-supplied decision about one exact source snapshot, separate from its contents.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Review {
    pub workspace_id: String,
    pub source_id: String,
    pub revision: String,
    pub source_kind: String,
    pub state: String,
    pub approval_id: String,
    pub authority: String,
}

/// A rejected source supplies no usable inventory.
#[derive(Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub code: &'static str,
    pub reference: String,
}

fn error(code: &'static str, reference: impl Into<String>) -> Diagnostic {
    Diagnostic {
        code,
        reference: reference.into(),
    }
}

impl Review {
    fn check(&self, kind: &str, id: &str, revision: &str) -> Result<(), Diagnostic> {
        if [id, revision, &self.workspace_id]
            .iter()
            .any(|s| s.trim().is_empty())
        {
            return Err(error("invalid-source", id));
        }
        if self.source_kind != kind || self.source_id != id {
            return Err(error("wrong-source", id));
        }
        if self.revision != revision {
            return Err(error("stale-source", revision));
        }
        match self.state.as_str() {
            "draft" => Err(error("draft-source", id)),
            "obsolete" => Err(error("obsolete-source", id)),
            "approved" if self.authority == "intended" && !self.approval_id.trim().is_empty() => {
                Ok(())
            }
            _ => Err(error("unapproved-source", id)),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Decision {
    version: u32,
    id: String,
    revision: String,
    title: String,
    elements: Vec<Element>,
    relationships: Vec<Relationship>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Element {
    id: String,
    name: String,
    kind: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Relationship {
    id: String,
    kind: String,
    from: String,
    to: String,
}

/// Project a portable, structured ADR v1. Free-form prose is never parsed.
pub fn project_decision(input: &Value, review: &Review) -> Result<Value, Diagnostic> {
    let decision: Decision = serde_json::from_value(input.clone())
        .map_err(|e| error("invalid-source", e.to_string()))?;
    if decision.version != 1 {
        return Err(error("unsupported-source", decision.version.to_string()));
    }
    review.check("adr", &decision.id, &decision.revision)?;
    let mut kinds = BTreeMap::new();
    let mut nodes = Vec::new();
    for element in &decision.elements {
        if !matches!(
            element.kind.as_str(),
            "capability" | "component" | "service" | "interface"
        ) {
            return Err(error("unsupported-type", &element.kind));
        }
        if kinds.insert(&element.id, element.kind.as_str()).is_some() {
            return Err(error("ambiguous-identity", &element.id));
        }
        nodes.push(json!({"id":element.id,"kind":element.kind,"name":element.name}));
    }
    let mut relations = Vec::new();
    for edge in &decision.relationships {
        let from = kinds.get(&edge.from).copied();
        let to = kinds.get(&edge.to).copied();
        match (edge.kind.as_str(), from, to) {
            ("realizes", Some("component" | "service"), Some("capability"))
            | ("exposes", Some("component" | "service"), Some("interface")) => {}
            ("realizes" | "exposes", ..) => {
                return Err(error("incompatible-relationship", &edge.id));
            }
            _ => return Err(error("unsupported-type", &edge.kind)),
        }
        relations.push(
            json!({"id":edge.id,"kind":edge.kind,"sourceNodeId":edge.from,"targetNodeId":edge.to}),
        );
    }
    inventory(
        review,
        &decision.title,
        nodes,
        relations,
        json!({"formatVersion":1}),
        vec![],
    )
}

// Detect collisions before normalization can replace records or synthesize IDs.
fn inventory(
    review: &Review,
    title: &str,
    mut nodes: Vec<Value>,
    mut relations: Vec<Value>,
    source: Value,
    diagnostics: Vec<Value>,
) -> Result<Value, Diagnostic> {
    if title.trim().is_empty() || nodes.is_empty() {
        return Err(error("invalid-source", &review.source_id));
    }
    for records in [&mut nodes, &mut relations] {
        let mut ids = BTreeSet::new();
        for record in records.iter_mut() {
            let id = record["id"].as_str().unwrap_or_default().to_owned();
            if id.trim().is_empty()
                || record
                    .get("name")
                    .is_some_and(|s| s.as_str().is_none_or(|n| n.trim().is_empty()))
            {
                return Err(error("invalid-source", id));
            }
            if !ids.insert(id.clone()) {
                return Err(error("ambiguous-identity", id));
            }
            record["authority"] = json!(review.authority);
            record["source"] =
                json!({"sourceId":review.source_id,"revision":review.revision,"reference":id});
        }
        records.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    }
    let workspace = normalize_workspace(&json!({
        "workspaceId":review.workspace_id, "workspaceName":title, "workspaceRoot":review.source_id,
        "nodes":nodes, "relations":relations, "diagnostics":diagnostics,
        "metadata":{"projectionVersion":1,"sourceKind":review.source_kind,"approvalId":review.approval_id,"source":source},
        "capabilities":[{"id":"architecture-intent","version":"1","producer":review.source_kind,"status":"available"}]
    })).map_err(|e| error("invalid-source", e.to_string()))?;
    Ok(
        json!({"sourceId":review.source_id,"revision":review.revision,"authority":review.authority,"workspace":workspace}),
    )
}
