//! Operator-registered integrations. Never look up an executable in repository
//! configuration, the working directory or PATH.
use crate::{
    Failure, Result,
    input::{self, list},
    validate,
};
use anarchitects_governance_core::{
    assessment::{assess_policy, assessment_signals, finish_assessment},
    metrics::calculate_metrics,
    normalize_workspace,
    signals::merge_signals,
};
use serde_json::{Value, json};
use std::{
    env,
    io::{BufWriter, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

const PROTOCOL: &str = "agov.integration/1";

pub struct Integration {
    pub id: String,
    executable: PathBuf,
    extraction: Value,
    extension: Value,
}

fn protocol(message: impl Into<String>) -> Failure {
    Failure::new(3, "invalid_adapter_response", message)
}
fn failed(error: impl std::fmt::Display) -> Failure {
    Failure::new(3, "unhandled_error", error.to_string())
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
            return Err(Failure::new(
                2,
                "invalid_config",
                format!("{key} must name an absolute executable path."),
            ));
        }
        if !executable.is_file() {
            return Err(Failure::new(
                3,
                "adapter_not_found",
                format!("Check the integration installed at {key}."),
            ));
        }
        if list(&config["extensions"]).iter().any(|name| name != id) {
            return Err(Failure::new(
                2,
                "invalid_config",
                "An executable integration supplies its own extension. Use the npm adapter for JS extensions.",
            ));
        }
        let options = |key: &str| config[key].get(id).cloned().unwrap_or(json!({}));
        Ok(Some(Self {
            id: id.into(),
            executable,
            extraction: json!({"root":root,"base":base,"options":options("adapterOptions")}),
            extension: options("extensionOptions"),
        }))
    }

    fn call(&self, operation: &str, input: &Value) -> Result<Value> {
        let unavailable = |e: std::io::Error| {
            Failure::new(
                3,
                "host_unavailable",
                format!("{} {operation}: {e}", self.id),
            )
        };
        let mut child = Command::new(&self.executable)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(unavailable)?;
        let stdin = child.stdin.take().unwrap();
        let request =
            json!({"protocol":PROTOCOL,"adapter":self.id,"operation":operation,"input":input});
        // Drain stdout while streaming large workspaces, including on early rejection.
        let output = std::thread::scope(|scope| {
            let writer = scope.spawn(move || {
                let mut pipe = BufWriter::new(stdin);
                serde_json::to_writer(&mut pipe, &request)?;
                pipe.flush()
            });
            let output = child.wait_with_output().map_err(unavailable)?;
            if !output.status.success() {
                return Err(Failure::new(
                    3,
                    "adapter_failed",
                    format!("{} {operation} failed with {}.", self.id, output.status),
                ));
            }
            writer
                .join()
                .map_err(|_| protocol("Adapter input failed."))?
                .map_err(unavailable)?;
            Ok(output)
        })?;
        let response = serde_json::from_slice(&output.stdout).map_err(|_| {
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
            let (exit, code) = match error["code"].as_str() {
                Some("invalid_config") => (2, "invalid_config"),
                Some("workspace_load_failed") if operation == "extract" => {
                    (3, "workspace_load_failed")
                }
                Some("extension_failed") if operation == "interpret" => (3, "extension_failed"),
                _ => return Err(protocol("Unknown integration failure.")),
            };
            let message = error["message"]
                .as_str()
                .ok_or_else(|| protocol("Missing integration error message."))?;
            return Err(Failure::new(exit, code, message)
                .details(json!({"adapter":self.id,"diagnostics":list(&error["diagnostics"])})));
        }
        if !response["result"].is_object() {
            return Err(protocol("Missing integration result."));
        }
        Ok(response["result"].take())
    }

    pub fn load(&self, validate_only: bool) -> Result<(Value, Option<Value>)> {
        let mut result = match self.call("extract", &self.extraction) {
            Ok(value) => value,
            Err(e)
                if validate_only
                    && e.error["code"] == "agov.cli.workspace_load_failed"
                    && !list(&e.error["details"]["diagnostics"]).is_empty() =>
            {
                return Ok((
                    validation(
                        &self.id,
                        json!({"diagnostics":e.error["details"]["diagnostics"]}),
                        false,
                    ),
                    None,
                ));
            }
            Err(e) => return Err(e),
        };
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
        if validate_only {
            return Ok((validation(&self.id, workspace, true), None));
        }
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

pub fn profile(path: Option<&Path>, mut defaults: Option<Value>) -> Result<Value> {
    if let Some(doc) = &mut defaults
        && !validate::profile(doc).is_empty()
    {
        return Err(protocol("Invalid integration default profile."));
    }
    if let Some(path) = path {
        return input::load_profile(path, false, defaults);
    }
    defaults.ok_or_else(|| Failure::new(2, "missing_profile", "Supply a governance profile."))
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

fn validation(id: &str, workspace: Value, valid: bool) -> Value {
    let diagnostics = list(&workspace["diagnostics"]);
    let count = |severity: &str| {
        diagnostics
            .iter()
            .filter(|d| d["severity"] == severity)
            .count()
    };
    let mut result = json!({"command":"workspace validate","success":valid,"adapterPackage":id,
        "summary":{"status":if valid{"valid"}else{"invalid"},"nodeCount":list(&workspace["nodes"]).len(),
        "relationCount":list(&workspace["relations"]).len(),"errorCount":count("error"),
        "warningCount":count("warning"),"diagnosticCount":diagnostics.len()},
        "diagnostics":diagnostics});
    if valid {
        result["summary"]["workspaceName"] = workspace["name"].clone();
        result.as_object_mut().unwrap().remove("diagnostics");
        result["workspace"] = workspace;
    }
    result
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
