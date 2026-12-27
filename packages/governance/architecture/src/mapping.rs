//! Translate host-reviewed bindings and scoped conventions into Core v1 candidates.
//! Inventory producers own discovery. This module never searches names or paths.
use super::{Diagnostic, error};
use anarchitects_governance_core::architecture;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rules {
    version: u32,
    mappings: Vec<Mapping>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Mapping {
    id: String,
    from: Value,
    source_revision: String,
    target_workspace_id: String,
    target_revision: String,
    candidates: Vec<Candidate>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Candidate {
    id: String,
    source_id: String,
    revision: String,
    authority: String,
    algorithm_version: String,
    confidence: f64,
    version_range: Option<Value>,
    selector: Selector,
}

#[derive(Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
enum Selector {
    Explicit {
        to: Value,
        review_id: String,
        previous_name: Option<String>,
    },
    Inferred {
        to: Value,
    },
    Metadata {
        validation_id: String,
    },
    Convention {
        configuration_id: String,
        key: String,
    },
}

impl Selector {
    fn qualification(&self) -> Value {
        match self {
            Self::Explicit { review_id, .. } => {
                json!({"method":"explicit","reviewState":"approved","reviewId":review_id})
            }
            Self::Inferred { .. } => json!({"method":"inferred","reviewState":"proposed"}),
            Self::Metadata { validation_id } => {
                json!({"method":"metadata","reviewState":"validated","validationId":validation_id})
            }
            Self::Convention {
                configuration_id, ..
            } => {
                json!({"method":"convention","reviewState":"configured","configurationId":configuration_id})
            }
        }
    }

    fn targets(&self, mapping: &Mapping, inventories: &[Value]) -> Result<Vec<Value>, Diagnostic> {
        if let Self::Explicit { to, .. } | Self::Inferred { to } = self {
            return Ok(vec![to.clone()]);
        }
        let mut targets = Vec::new();
        for inventory in inventories {
            let workspace = &inventory["workspace"];
            if workspace["id"] != mapping.target_workspace_id {
                continue;
            }
            for node in workspace["nodes"].as_array().into_iter().flatten() {
                let meta = &node["metadata"];
                let matches = match self {
                    Self::Metadata { validation_id } => {
                        let binding = &meta["realization"];
                        if binding["validationId"] != *validation_id
                            || binding["from"] != mapping.from
                        {
                            continue;
                        }
                        if binding["sourceRevision"] != mapping.source_revision
                            || binding["targetRevision"] != mapping.target_revision
                        {
                            return Err(error("stale-metadata", validation_id));
                        }
                        true
                    }
                    Self::Convention { key, .. } => {
                        !key.trim().is_empty() && meta["architectureKey"] == *key
                    }
                    _ => false,
                };
                if matches {
                    targets.push(
                        json!({"workspaceId":mapping.target_workspace_id,"nodeId":node["id"]}),
                    );
                }
            }
        }
        Ok(targets)
    }
}

fn node_name<'a>(inventories: &'a [Value], target: &Value) -> Option<&'a str> {
    let workspace = inventories
        .iter()
        .find(|i| i["workspace"]["id"] == target["workspaceId"])?;
    let node = workspace["workspace"]["nodes"]
        .as_array()?
        .iter()
        .find(|node| node["id"] == target["nodeId"])?;
    node["name"].as_str()
}

/// Expand a versioned rule set into ordinary composition links. Core owns all
/// reference validation, ranking, coverage and per-expectation verdicts.
pub fn evaluate(
    environment: &Value,
    rules: &Value,
    expectations: &[Value],
) -> Result<Value, Diagnostic> {
    let (request, plan) = prepare(environment, rules, expectations)?;
    architecture::assess(&request, &plan).map_err(|e| error("invalid-assessment", e.to_string()))
}

/// Expand the same rules and return Core's reconciliation snapshot.
pub fn reconcile(
    environment: &Value,
    rules: &Value,
    expectations: &[Value],
) -> Result<Value, Diagnostic> {
    let (request, plan) = prepare(environment, rules, expectations)?;
    architecture::reconcile(&request, &plan).map_err(|e| error("invalid-assessment", e.to_string()))
}

fn prepare(
    environment: &Value,
    rules: &Value,
    expectations: &[Value],
) -> Result<(Value, Value), Diagnostic> {
    let rules: Rules = serde_json::from_value(rules.clone())
        .map_err(|e| error("invalid-mapping", e.to_string()))?;
    if rules.version != 1 {
        return Err(error("unsupported-mapping", rules.version.to_string()));
    }
    let inventories = environment["inventories"]
        .as_array()
        .ok_or_else(|| error("invalid-environment", "inventories"))?;
    let mut request = json!({"environment":environment});
    let links = request["environment"]["links"]
        .as_array_mut()
        .ok_or_else(|| error("invalid-environment", "links"))?;
    let mut mappings = Vec::new();
    for mapping in rules.mappings {
        let mut ids = Vec::new();
        let mut seen = BTreeSet::new();
        for candidate in &mapping.candidates {
            if candidate.id.trim().is_empty() || !seen.insert(&candidate.id) {
                return Err(error("invalid-candidate-id", &candidate.id));
            }
            let mut qualification = candidate.selector.qualification();
            qualification["sourceRevision"] = json!(mapping.source_revision);
            qualification["targetRevision"] = json!(mapping.target_revision);
            qualification["algorithmVersion"] = json!(candidate.algorithm_version);
            qualification["confidence"] = json!(candidate.confidence);
            if let Some(range) = &candidate.version_range {
                qualification["versionRange"] = range.clone();
            }
            for to in candidate.selector.targets(&mapping, inventories)? {
                // A tuple avoids delimiter collisions and preserves IDs across renames.
                let id = json!([
                    mapping.id,
                    candidate.id,
                    mapping.from["workspaceId"],
                    mapping.from["nodeId"],
                    mapping.from["relationId"],
                    to["workspaceId"],
                    to["nodeId"],
                    to["relationId"]
                ])
                .to_string();
                let mut link = json!({
                    "id":id,"kind":"implemented-by","from":mapping.from,"to":to,
                    "sourceId":candidate.source_id,"revision":candidate.revision,"authority":candidate.authority,
                    "qualification":qualification
                });
                // Inspect a display label only after an explicit identity has been supplied.
                if let Selector::Explicit {
                    previous_name: Some(previous),
                    ..
                } = &candidate.selector
                    && let Some(current) = node_name(inventories, &to)
                    && previous != current
                {
                    link["diagnostics"] =
                        json!([{"code":"target-renamed","previous":previous,"current":current}]);
                }
                links.push(link);
                ids.push(id);
            }
        }
        mappings.push(json!({"id":mapping.id,"from":mapping.from,"targetWorkspaceId":mapping.target_workspace_id,"candidateIds":ids}));
    }
    Ok((
        request,
        json!({"version":1,"mappings":mappings,"expectations":expectations}),
    ))
}
