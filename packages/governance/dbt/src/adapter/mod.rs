//! dbt artifact adapter. Return the public Core adapter input, before policy or scoring.
//! The dbt extension consumes the versioned facts; the host owns command selection.
mod artifacts;
mod metadata;
mod normalize;

use crate::{CONTRACT_VERSION, EXTENSION_ID};
use serde_json::{Value, json};
use std::path::Path;

/// Resolve explicit paths against the host's working directory. Never run dbt.
/// Both supported modes require valid project and manifest documents. Community
/// preserves partial resource evidence and diagnostics in either mode.
pub fn extract(base: &Path, input: &Value) -> Result<Value, Vec<Value>> {
    let artifacts = artifacts::load(base, input)?;
    Ok(normalize::workspace(&artifacts))
}

fn text(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| !s.trim().is_empty())
}

fn strings(v: &Value) -> Vec<&str> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(text)
        .collect()
}

fn extensions(data: Value) -> Value {
    json!({(EXTENSION_ID): {"extensionId": EXTENSION_ID, "contractVersion":CONTRACT_VERSION, "data":data}})
}

fn diagnostic(code: &str, message: impl Into<String>, recommendation: &str) -> Value {
    let (severity, kind, category) = match code {
        "incomplete_metadata" => ("info", "observation", "adapter"),
        "skipped_resource_type"
        | "unsupported_resource_shape"
        | "missing_resource_identity"
        | "partial_normalization"
        | "unresolved_dependency_target"
        | "dependency_target_not_normalized"
        | "unsupported_dependency_shape"
        | "partial_dependency_mapping" => ("warning", "warning", "adapter"),
        _ => ("error", "error", "configuration"),
    };
    json!({"source":"governance.dbt_adapter","code":format!("governance.dbt_adapter.{code}"),
        "message":message.into(),"severity":severity,"kind":kind,"category":category,
        "recommendation":recommendation})
}
