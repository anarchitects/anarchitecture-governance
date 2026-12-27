//! Resolve a host manifest into a version 1 environment for the shared runtime.
use crate::{Failure, Result, input::list, report::passes_policy};
use anarchitects_governance_runtime::{WorkspaceArtifact, assess_subject, load_environment};
use serde_json::{Value, json};
use std::{fs, path::Path};

fn invalid(message: impl Into<String>) -> Failure {
    Failure::new(2, "invalid_config", message)
}

pub fn load(path: &Path) -> Result<Value> {
    let data = fs::read(path).map_err(|error| {
        Failure::new(3, "environment_load_failed", error.to_string())
            .details(json!({"filePath": path}))
    })?;
    let mut manifest: Value = serde_json::from_slice(&data)
        .map_err(|error| Failure::new(2, "invalid_json", format!("{}: {error}", path.display())))?;
    let fields = manifest
        .as_object_mut()
        .ok_or_else(|| invalid("Expected an environment manifest."))?;
    let sources = fields
        .remove("sources")
        .ok_or_else(|| invalid("Missing sources."))?;
    let sources = sources
        .as_array()
        .filter(|items| !items.is_empty())
        .ok_or_else(|| invalid("Expected a nonempty sources array."))?;
    let mut profiles = match fields.remove("profiles") {
        None => Default::default(),
        Some(Value::Object(map)) => map,
        Some(_) => return Err(invalid("Expected profiles keyed by workspace ID.")),
    };
    for key in fields.keys() {
        if !matches!(
            key.as_str(),
            "version" | "id" | "asOf" | "links" | "requirements"
        ) {
            return Err(invalid(format!("Unknown environment field {key:?}.")));
        }
    }

    let base = path.parent().unwrap_or(Path::new("."));
    let mut paths = Vec::new();
    for (index, source) in sources.iter().enumerate() {
        let fields = source
            .as_object()
            .ok_or_else(|| invalid(format!("Expected an object at /sources/{index}.")))?;
        let file = fields
            .get("path")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| invalid(format!("Expected a file path at /sources/{index}/path.")))?;
        if let Some(key) = fields
            .keys()
            .find(|key| !matches!(key.as_str(), "path" | "sourceId" | "revision" | "authority"))
        {
            return Err(invalid(format!(
                "Unknown field {key:?} at /sources/{index}."
            )));
        }
        paths.push(base.join(file));
    }
    let files: Vec<_> = sources
        .iter()
        .zip(&paths)
        .map(|(source, path)| WorkspaceArtifact {
            path,
            source_id: source["sourceId"].as_str().unwrap_or_default(),
            revision: source["revision"].as_str().unwrap_or_default(),
            authority: source["authority"].as_str().unwrap_or_default(),
        })
        .collect();
    let mut environment = load_environment(manifest, &files)?;
    // Loading sorts inventories. Only the producer's workspace ID selects policy.
    for member in environment["inventories"].as_array_mut().unwrap() {
        let id = member["workspace"]["id"].as_str().unwrap();
        if let Some(profile) = profiles.remove(id) {
            member["profile"] = profile;
        }
    }
    if let Some(id) = profiles.keys().next() {
        return Err(invalid(format!(
            "Profile selects unknown workspace {id:?}."
        )));
    }
    Ok(environment)
}

pub fn assess(path: &Path) -> Result<Value> {
    let mut request = json!({});
    request["environment"] = load(path)?;
    let mut report = assess_subject(request)?;
    let success = report["status"] != "invalid"
        && list(&report["assessments"])
            .iter()
            .all(|item| passes_policy(&item["assessment"]));
    report["command"] = json!("assess");
    report["success"] = json!(success);
    Ok(report)
}
