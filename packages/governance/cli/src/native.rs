//! CLI projections and error codes for registered integrations.
use crate::{
    Failure, Result,
    input::{self, list},
};
use anarchitects_governance_runtime::Error;
pub use anarchitects_governance_runtime::Integration;
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, Ordering};

static CANCELLED: AtomicBool = AtomicBool::new(false);

pub fn enable_cancellation() -> Result<()> {
    ctrlc::set_handler(|| CANCELLED.store(true, Ordering::Relaxed))
        .map_err(|e| Failure::new(3, "host_unavailable", e.to_string()))
}

pub fn cancelled() -> bool {
    CANCELLED.load(Ordering::Relaxed)
}

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        let exit = match error.code {
            "invalid_config" | "missing_profile" => 2,
            _ => 3,
        };
        let failure = Failure::new(exit, error.code, error.message);
        if error.details.is_null() {
            failure
        } else {
            failure.details(error.details)
        }
    }
}

pub fn check_workspace(host: &Integration) -> Result<Value> {
    match host.load() {
        Ok((workspace, _)) => Ok(validation(&host.id, workspace, true)),
        Err(e)
            if e.code == "workspace_load_failed" && !list(&e.details["diagnostics"]).is_empty() =>
        {
            Ok(validation(&host.id, e.details, false))
        }
        Err(e) => Err(e.into()),
    }
}

pub fn profile(path: Option<&std::path::Path>, defaults: Option<Value>) -> Result<Value> {
    let defaults = anarchitects_governance_runtime::validated_defaults(defaults)?;
    if let Some(path) = path {
        return input::load_profile(path, false, defaults);
    }
    defaults.ok_or_else(|| Failure::new(2, "missing_profile", "Supply a governance profile."))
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
