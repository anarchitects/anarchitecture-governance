//! Workspace artifacts and operator-registered integrations for Governance hosts.
//! Never look up an executable in repository configuration, the working directory or PATH.
mod artifacts;
mod process;
mod subject;
pub mod validate;
use anarchitects_governance_core::{
    assessment::{assess_policy, assessment_signals, finish_assessment},
    metrics::calculate_metrics,
    normalize_workspace,
    signals::merge_signals,
};
pub use artifacts::{WorkspaceArtifact, load_environment};
use serde_json::{Value, json};
use std::{
    env,
    path::{Path, PathBuf},
};
pub use subject::{assess_subject, reconcile_environment};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const PACKAGE: &str = env!("CARGO_PKG_NAME");
pub const PROTOCOL: &str = "agov.integration/1";

#[derive(Debug)]
pub struct Error {
    pub code: &'static str,
    pub message: String,
    pub details: Value,
}
type Result<T> = std::result::Result<T, Error>;
impl Error {
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            details: Value::Null,
        }
    }
    fn details(mut self, details: Value) -> Self {
        self.details = details;
        self
    }
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map(Vec::as_slice).unwrap_or_default()
}

pub struct Integration {
    cancelled: fn() -> bool,
    pub id: String,
    executable: PathBuf,
    extraction: Value,
    extension: Value,
}

fn protocol(message: impl Into<String>) -> Error {
    Error::new("invalid_adapter_response", message)
}
fn failed(error: impl std::fmt::Display) -> Error {
    Error::new("unhandled_error", error.to_string())
}

impl Integration {
    pub fn resolve(id: &str, config: &Value, base: &Path, root: &Path) -> Result<Option<Self>> {
        // Keep scoped npm names, URLs and arbitrary JS adapter names on their existing route.
        if id.is_empty()
            || !id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        {
            return Ok(None);
        }
        let key = format!("AGOV_ADAPTER_{}", id.replace('-', "_").to_ascii_uppercase());
        let Some(path) = env::var_os(&key) else {
            return Ok(None);
        };
        let executable = PathBuf::from(path);
        if !executable.is_absolute() {
            return Err(Error::new(
                "invalid_config",
                format!("{key} must name an absolute executable path."),
            ));
        }
        if !executable.is_file() {
            return Err(Error::new(
                "adapter_not_found",
                format!("Check the integration installed at {key}."),
            ));
        }
        if list(&config["extensions"]).iter().any(|name| name != id) {
            return Err(Error::new(
                "invalid_config",
                "An executable integration supplies its own extension. Use the npm adapter for JS extensions.",
            ));
        }
        let options = |key: &str| config[key].get(id).cloned().unwrap_or(json!({}));
        Ok(Some(Self {
            id: id.into(),
            cancelled: || false,
            executable,
            extraction: json!({"root":root,"base":base,"options":options("adapterOptions")}),
            extension: options("extensionOptions"),
        }))
    }

    pub fn with_cancellation(mut self, cancelled: fn() -> bool) -> Self {
        self.cancelled = cancelled;
        self
    }

    fn call(&self, operation: &str, input: &Value) -> Result<Value> {
        let request =
            json!({"protocol":PROTOCOL,"adapter":self.id,"operation":operation,"input":input});
        let output = process::exchange(
            &self.executable,
            request,
            self.cancelled,
            process::TIMEOUT,
            process::MAX_BYTES,
        )?;
        let response = serde_json::from_slice(&output).map_err(|_| {
            protocol(format!(
                "Expected one JSON response from {} {operation}.",
                self.id
            ))
        })?;
        self.decode(operation, response)
    }

    fn decode(&self, operation: &str, mut response: Value) -> Result<Value> {
        if response["protocol"] != PROTOCOL
            || response["adapter"] != self.id
            || response["operation"] != operation
            || response.get("result").is_some() == response.get("error").is_some()
        {
            return Err(protocol("Incompatible integration response envelope."));
        }
        if let Some(error) = response.get("error") {
            let code = match error["code"].as_str() {
                Some("invalid_config") => "invalid_config",
                Some("workspace_load_failed") if operation == "extract" => "workspace_load_failed",
                Some("extension_failed") if operation == "interpret" => "extension_failed",
                _ => return Err(protocol("Unknown integration failure.")),
            };
            let message = error["message"]
                .as_str()
                .ok_or_else(|| protocol("Missing integration error message."))?;
            return Err(Error::new(code, message)
                .details(json!({"adapter":self.id,"diagnostics":list(&error["diagnostics"])})));
        }
        if !response["result"].is_object() {
            return Err(protocol("Missing integration result."));
        }
        Ok(response["result"].take())
    }

    pub fn load(&self) -> Result<(Value, Option<Value>)> {
        let mut result = self.call("extract", &self.extraction)?;
        let adapter = &result["adapterResult"];
        let nodes = rows(adapter, "nodes", &["id"])?;
        let ids: std::collections::HashSet<_> =
            nodes.iter().filter_map(|n| n["id"].as_str()).collect();
        if ids.len() != nodes.len() {
            return Err(protocol("Duplicate node IDs."));
        }
        for edge in rows(adapter, "relations", &["sourceNodeId", "targetNodeId"])? {
            if ["sourceNodeId", "targetNodeId"]
                .iter()
                .any(|key| !ids.contains(edge[*key].as_str().unwrap()))
            {
                return Err(protocol("Unknown relation endpoint."));
            }
        }
        rows(adapter, "diagnostics", &["code", "message"])?;
        let workspace = json!(normalize_workspace(adapter).map_err(|e| protocol(e.to_string()))?);
        let defaults = result.get_mut("defaultProfile").map(Value::take);
        Ok((workspace, defaults))
    }

    pub fn assess(&self, mut workspace: Value, profile: &Value, top: bool) -> Result<Value> {
        let result = self.call(
            "interpret",
            &json!({"workspace":workspace,"profile":profile,"options":self.extension}),
        )?;
        apply_classifications(&mut workspace, &result["classifications"])?;
        assess(&workspace, profile, top, &result)
    }
}

pub fn validated_defaults(mut defaults: Option<Value>) -> Result<Option<Value>> {
    if let Some(doc) = &mut defaults
        && !validate::profile(doc).is_empty()
    {
        return Err(protocol("Invalid integration default profile."));
    }
    Ok(defaults)
}

fn rows<'a>(result: &'a Value, key: &str, fields: &[&str]) -> Result<&'a [Value]> {
    result[key]
        .as_array()
        .filter(|items| {
            items.iter().all(|row| {
                fields
                    .iter()
                    .all(|field| row[*field].as_str().is_some_and(|s| !s.trim().is_empty()))
            })
        })
        .map(Vec::as_slice)
        .ok_or_else(|| protocol(format!("Invalid or missing {key}.")))
}

fn apply_classifications(workspace: &mut Value, changes: &Value) -> Result<()> {
    let changes = changes
        .as_object()
        .ok_or_else(|| protocol("Expected classifications by node ID."))?;
    let mut matched = 0;
    for node in workspace["nodes"].as_array_mut().unwrap() {
        if let Some(fields) = node["id"].as_str().and_then(|id| changes.get(id)) {
            matched += 1;
            let fields = fields
                .as_object()
                .ok_or_else(|| protocol("Invalid classification."))?;
            for (key, value) in fields {
                let current = &node["classification"][key];
                if !current.is_null() && current != value {
                    return Err(protocol("Integration changed an existing classification."));
                }
                if !node["classification"].is_object() && !node["classification"].is_null() {
                    return Err(protocol("Invalid node classification."));
                }
                node["classification"][key] = value.clone();
            }
        }
    }
    if matched != changes.len() {
        return Err(protocol("Unknown classification subject."));
    }
    Ok(())
}

fn assess(workspace: &Value, profile: &Value, top: bool, result: &Value) -> Result<Value> {
    let extension = rows(result, "diagnostics", &["code", "message"])?;
    let mut capabilities = list(&workspace["capabilities"]).to_vec();
    capabilities.extend_from_slice(rows(result, "capabilities", &["id"])?);
    let findings = rows(result, "violations", &["id", "severity", "message"])?;
    if findings
        .iter()
        .any(|v| !matches!(v["severity"].as_str(), Some("error" | "warning" | "info")))
    {
        return Err(protocol("Invalid violation severity."));
    }
    let observations = rows(result, "signals", &["id", "source", "severity", "message"])?;
    let metrics = rows(result, "measurements", &["id"])?;
    if metrics.iter().any(|m| !m["score"].is_number()) {
        return Err(protocol("Invalid measurement score."));
    }
    let suggestions = rows(result, "recommendations", &["id", "title"])?;
    let diagnostics = list(&workspace["diagnostics"]);
    let mut warnings: Vec<_> = diagnostics
        .iter()
        .chain(extension)
        .filter(|d| d["severity"] != "info")
        .map(|d| {
            format!(
                "{}: {}",
                d["code"].as_str().unwrap_or_default(),
                d["message"].as_str().unwrap_or_default()
            )
        })
        .collect();
    warnings.sort();
    let input = json!({"profile":profile,"includeTopSignals":top,"assessmentExtensions":workspace["extensions"],"warnings":warnings});
    let application = assess_policy(&input, workspace).map_err(failed)?;
    let mut violations = list(&application["activePolicyViolations"]).to_vec();
    violations.extend_from_slice(findings);
    let core = assessment_signals(&input, workspace, &application).map_err(failed)?;
    let signals = merge_signals(core.into_iter().chain(observations.iter().cloned()));
    let mut measurements = calculate_metrics(workspace, &signals, profile);
    measurements.extend_from_slice(metrics);
    let mut assessment = finish_assessment(
        &input,
        workspace,
        &application,
        &violations,
        &signals,
        &measurements,
    );
    let mut recommendations = list(&assessment["recommendations"]).to_vec();
    recommendations.extend_from_slice(suggestions);
    recommendations.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    recommendations.dedup_by(|a, b| a["id"] == b["id"]);
    assessment["recommendations"] = json!(recommendations);
    assessment["metadata"] =
        json!({"adapterDiagnostics":diagnostics,"extensionDiagnostics":extension});
    Ok(
        json!({"workspace":workspace,"assessment":assessment,"violations":violations,"signals":signals,
        "measurements":measurements,"recommendations":recommendations,"diagnostics":diagnostics,
        "extensionDiagnostics":extension,"capabilities":capabilities}),
    )
}
