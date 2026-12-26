//! Interpret canonical dbt evidence without loading artifacts or evaluating Core policy.
mod contracts;
mod diagnostics;
mod facts;
mod metrics;
mod recommendations;
mod rules;
mod signals;

use crate::EXTENSION_ID;
use anarchitects_governance_core::GovernanceRuntimeReference;
use facts::{Edge, Graph, Node};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

pub use contracts::validate_expansion;

/// Extension outputs for the host's public Core assessment stages.
/// Evaluate built-ins against the enriched workspace, merge signals through
/// Core, then append these measurements before calculating overall health.
#[derive(Debug)]
pub struct Contributions {
    pub workspace: Value,
    pub diagnostics: Vec<Value>,
    pub violations: Vec<Value>,
    pub signals: Vec<Value>,
    pub measurements: Vec<Value>,
    pub recommendations: Vec<Value>,
}

/// Accept a normalized Core workspace and the host's profile and extension options.
/// Malformed envelopes return path-specific issues before any rules run.
/// Absent optional metadata produces diagnostics alongside the remaining findings.
pub fn interpret(
    workspace: &Value,
    profile: &Value,
    options: &Value,
) -> Result<Contributions, Vec<Value>> {
    contracts::validate_workspace(workspace)?;
    let mut enriched = workspace.clone();
    facts::enrich(&mut enriched);
    let graph = Graph::new(&enriched, profile);
    let diagnostics = diagnostics::build(&graph);
    let signals = signals::build(&graph, &diagnostics, options);
    let violations = rules::evaluate(&graph, &signals, &diagnostics);
    let measurements = metrics::measure(&graph, &diagnostics, &signals, &violations);
    let recommendations =
        recommendations::build(&graph, &diagnostics, &signals, &violations, &measurements);
    Ok(Contributions {
        workspace: enriched,
        diagnostics,
        violations,
        signals,
        measurements,
        recommendations,
    })
}

fn list(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
fn strings(v: &Value) -> Vec<&str> {
    list(v).iter().filter_map(Value::as_str).collect()
}
fn sorted<'a>(ids: impl IntoIterator<Item = &'a str>) -> Vec<&'a str> {
    let mut ids: Vec<_> = ids.into_iter().collect();
    ids.sort_unstable_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    ids.dedup();
    ids
}
fn stable_id(kind: &str, parts: &[&str]) -> String {
    let digest = Sha256::digest(parts.join("|"));
    format!("dbt-{kind}-{}", &format!("{digest:x}")[..16])
}
fn reference(node: &str, edge: Option<&Edge>, related: bool) -> Value {
    json!(GovernanceRuntimeReference {
        node_id: Some(node.into()),
        relation_id: edge.map(|e| e.id.to_owned()),
        related_node_ids: edge
            .map(|e| sorted([node, e.target.id])
                .into_iter()
                .map(String::from)
                .collect())
            .or_else(|| related.then(|| vec![node.to_owned()])),
        related_relation_ids: edge.map(|e| vec![e.id.to_owned()]),
    })
}
