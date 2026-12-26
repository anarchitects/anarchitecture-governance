//! Translate standalone documents into the public Core input contract.
use crate::{Failure, Result, validate};
use anarchitects_governance_core::normalize_workspace;
use serde_json::{Value, json};
use std::{fs, path::Path};

pub fn list(value: &Value) -> &[Value] {
    value.as_array().map(Vec::as_slice).unwrap_or_default()
}

fn validation(
    kind: &str,
    path: &Path,
    doc: Value,
    issues: Vec<Value>,
    diagnostic: Option<Value>,
) -> Value {
    let valid = issues.is_empty() && diagnostic.is_none();
    let mut result = json!({
        "command":format!("{kind} validate"), "success":valid,
        (format!("{kind}Path")):path,
        "summary":{"status":if valid{"valid"}else{"invalid"},"errorCount":issues.len(),"warningCount":0},
    });
    if kind == "workspace" {
        result["summary"]["diagnosticCount"] = json!(usize::from(diagnostic.is_some()));
        result["summary"]["nodeCount"] = json!(list(&doc["nodes"]).len());
        result["summary"]["relationCount"] = json!(list(&doc["relations"]).len());
    }
    if valid {
        result["summary"][format!("{kind}Name")] = doc["name"].clone();
        result[kind] = doc;
    } else if let Some(error) = diagnostic {
        result["diagnostics"] = json!([error]);
    } else {
        result["errors"] = json!(issues);
    }
    result
}

fn invalid(kind: &str, path: &Path, issues: Vec<Value>) -> Failure {
    Failure::new(
        3,
        &format!("invalid_{kind}"),
        format!(
            "{} validation failed for {path:?} with {} issue{}.",
            if kind == "workspace" {
                "Generic workspace"
            } else {
                "Standalone governance profile"
            },
            issues.len(),
            if issues.len() == 1 { "" } else { "s" }
        ),
    )
    .details(json!({"filePath":path,"issues":issues}))
}

pub fn profile(path: &Path, validate_only: bool) -> Result<Value> {
    load_profile(path, validate_only, None)
}

pub fn load_profile(path: &Path, validate_only: bool, defaults: Option<Value>) -> Result<Value> {
    let failed = |reason: &str, message: String| {
        if validate_only {
            return Failure::new(2, "invalid_config", message);
        }
        Failure::new(3, "profile_load_failed", message).details(json!({
            "filePath": path,
            "loaderCode": format!("governance.profile_loader.{reason}")
        }))
    };
    let bytes = fs::read(path).map_err(|_| {
        failed(
            "read_failed",
            format!("Failed to read governance profile file {path:?}."),
        )
    })?;
    let yaml = defaults.is_some()
        && matches!(
            path.extension().and_then(|s| s.to_str()),
            Some("yml" | "yaml")
        );
    let parsed = if yaml {
        serde_yaml_ng::from_slice::<Value>(&bytes).ok()
    } else {
        serde_json::from_slice::<Value>(&bytes).ok()
    };
    let mut doc = parsed.ok_or_else(|| {
        let format = if yaml { "YAML" } else { "JSON" };
        failed(
            "parse_error",
            format!("Failed to parse {format} governance profile file {path:?}."),
        )
    })?;
    if let Some(defaults) = defaults {
        fill_defaults(&mut doc, &defaults);
    }
    let issues = validate::profile(&mut doc);
    if validate_only {
        Ok(validation("profile", path, doc, issues, None))
    } else if issues.is_empty() {
        Ok(doc)
    } else {
        Err(invalid("profile", path, issues))
    }
}

// Only fill missing fields. Explicit values must still pass profile validation.
// Each rule replaces its default as a unit, including its enabled state.
fn fill_defaults(doc: &mut Value, defaults: &Value) {
    if let (Some(map), Some(base)) = (doc.as_object_mut(), defaults.as_object()) {
        for (key, value) in base {
            if let Some(entry) = map.get_mut(key) {
                if matches!(
                    key.as_str(),
                    "ownership" | "health" | "statusThresholds" | "rules"
                ) {
                    fill_defaults(entry, value);
                }
            } else {
                map.insert(key.clone(), value.clone());
            }
        }
    }
}

fn read_workspace(
    path: &Path,
) -> std::result::Result<(Value, &'static str), (&'static str, String)> {
    let format = match path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "json" => "json",
        "yaml" | "yml" => "yaml",
        _ => {
            return Err((
                "unsupported_extension",
                format!(
                    "Unsupported workspace file extension for {path:?}. Expected .json, .yaml, or .yml."
                ),
            ));
        }
    };
    let bytes = fs::read(path).map_err(|_| {
        (
            "read_failed",
            format!("Failed to read workspace file {path:?}."),
        )
    })?;
    let value = if format == "json" {
        serde_json::from_slice(&bytes).map_err(|e| e.to_string())
    } else {
        serde_yaml_ng::from_slice(&bytes).map_err(|e| e.to_string())
    }
    .map_err(|e| ("parse_error", format!("Cannot parse {path:?}: {e}")))?;
    Ok((value, format))
}

pub fn workspace(path: &Path, validate_only: bool) -> Result<Value> {
    let (mut doc, format) = match read_workspace(path) {
        Ok(pair) => pair,
        Err((reason, message)) => {
            let code = format!("governance.workspace_loader.{reason}");
            if validate_only {
                let diagnostic = json!({
                    "code": code,
                    "message": message,
                    "details": {"filePath": path},
                    "source": "governance-cli:workspace-loader"
                });
                return Ok(validation(
                    "workspace",
                    path,
                    Value::Null,
                    vec![],
                    Some(diagnostic),
                ));
            }
            return Err(Failure::new(3, "workspace_load_failed", message)
                .details(json!({"filePath":path,"loaderCode":code})));
        }
    };
    let issues = validate::workspace(&doc);
    if !issues.is_empty() {
        if validate_only {
            return Ok(validation("workspace", path, Value::Null, issues, None));
        }
        return Err(invalid("workspace", path, issues));
    }
    let header = &mut doc["workspace"];
    if header["id"].is_null() {
        header["id"] = header["name"].clone();
    }
    if header["root"].is_null() {
        header["root"] = json!(".");
    }
    let mut capabilities = vec![
        json!({"id":"capability:manual-workspace","data":{"format":format,"schemaVersion":1}}),
    ];
    capabilities.extend_from_slice(list(&header["capabilities"]));
    header["capabilities"] = Value::Array(capabilities);
    // Core assigns implicit relation IDs by position.
    for (key, fields) in [
        ("nodes", &["id"][..]),
        (
            "relations",
            &["id", "sourceNodeId", "targetNodeId", "kind"][..],
        ),
    ] {
        if let Some(rows) = doc[key].as_array_mut() {
            rows.sort_by(|a, b| {
                fields
                    .iter()
                    .map(|k| a[k].as_str().cmp(&b[k].as_str()))
                    .find(|c| !c.is_eq())
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
        }
    }
    let normalized = normalize_workspace(&doc)
        .map_err(|e| Failure::new(3, "invalid_workspace", e.to_string()))?;
    let value = json!(normalized);
    if validate_only {
        Ok(validation("workspace", path, value, issues, None))
    } else {
        Ok(value)
    }
}
