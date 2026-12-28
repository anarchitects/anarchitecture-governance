//! Host policy and views over the same read-only Core reconciliation.
mod remediation;

use crate::{Failure, Result, environment, input::list};
use anarchitects_governance_runtime::reconcile_environment;
use serde_json::{Value, json};
use std::{fs, path::Path};

fn invalid(message: impl Into<String>) -> Failure {
    Failure::new(2, "invalid_config", message)
}

fn load_plan(path: &Path) -> Result<(Value, Value)> {
    let bytes = fs::read(path).map_err(|e| {
        Failure::new(3, "plan_load_failed", e.to_string()).details(json!({"filePath":path}))
    })?;
    let mut plan: Value = serde_json::from_slice(&bytes)
        .map_err(|e| Failure::new(2, "invalid_json", format!("{}: {e}", path.display())))?;
    let baseline = plan
        .as_object_mut()
        .and_then(|p| p.remove("baseline"))
        .ok_or_else(|| invalid("Missing approved baseline."))?;
    let keys = [
        "id",
        "revision",
        "approvalId",
        "environmentId",
        "ruleVersion",
    ];
    if baseline.as_object().is_none_or(|b| b.len() != keys.len())
        || keys
            .iter()
            .any(|key| baseline[key].as_str().is_none_or(|s| s.trim().is_empty()))
    {
        return Err(invalid(
            "Expected baseline id, revision, approvalId, environmentId and ruleVersion.",
        ));
    }
    if list(&plan["expectations"]).is_empty() {
        return Err(invalid("Expected a nonempty architecture plan."));
    }
    Ok((baseline, plan))
}

// Never gate on a filtered view, a count of findings (which includes waivers)
// or an aggregate health score. Source failures are independent of policy.
fn gate(outcomes: &[Value], fail_on: &str) -> Value {
    let unavailable = outcomes.iter().any(|o| o["category"] == "unavailable");
    let violated = outcomes.iter().any(|o| o["status"] == "violated");
    let applicable = outcomes.iter().any(|o| o["status"] != "not-applicable");
    let incomplete = !applicable
        || outcomes
            .iter()
            .any(|o| o["status"] == "partial" || o["status"] == "unverified");
    let (status, exit) = if unavailable {
        ("source-error", 3)
    } else if violated && matches!(fail_on, "both" | "violation") {
        ("violation", 1)
    } else if incomplete && matches!(fail_on, "both" | "unverified") {
        ("unverified", 4)
    } else {
        ("passed", 0)
    };
    json!({"failOn":fail_on,"status":status,"exitCode":exit,
           "hasViolation":violated,"incomplete":incomplete,"hasApplicableChecks":applicable})
}

pub fn run(
    command: &str,
    manifest: &Path,
    path: &Path,
    focus: Option<&str>,
    fail_on: &str,
    context: Option<&Path>,
) -> Result<Value> {
    let (baseline, plan) = load_plan(path)?;
    let environment = environment::load(manifest)?;
    if baseline["environmentId"] != environment["id"] {
        return Err(invalid("Baseline selects a different environment."));
    }
    let mut report = reconcile_environment(environment, &plan)
        .map_err(|e| Failure::new(2, e.code, e.message).details(e.details))?;
    if report["status"] == "invalid" {
        return Err(
            invalid("Invalid architecture environment.").details(report["diagnostics"].take())
        );
    }
    if baseline["ruleVersion"] != report["ruleVersion"] {
        return Err(invalid(
            "Baseline requires a different reconciliation rule version.",
        ));
    }
    let policy = gate(list(&report["outcomes"]), fail_on);
    report["command"] = json!(command);
    report["success"] = json!(policy["exitCode"] == 0);
    report["gate"] = policy;
    report["baseline"] = baseline;
    if let Some(id) = focus {
        let outcome = list(&report["outcomes"])
            .iter()
            .find(|o| o["expectation"]["id"] == id)
            .ok_or_else(|| invalid(format!("Unknown expectation {id:?}.")))?;
        let mapping = outcome["expectation"]["mappingId"].clone();
        for key in ["outcomes", "findings"] {
            report[key]
                .as_array_mut()
                .unwrap()
                .retain(|o| o["expectation"]["id"] == id);
        }
        report["mappings"]
            .as_array_mut()
            .unwrap()
            .retain(|m| m["id"] == mapping);
        report["focus"] = json!(id);
    }
    if command == "plan" {
        report["remediation"] = remediation::plan(&report, context)?;
        report["recommendations"] = Value::Array(list(&report["findings"]).iter().map(|finding| json!({
            "findingId":finding["id"], "diagnosticRef":finding["expectation"]["diagnosticRef"],
            "suggestion":finding["hint"], "executed":false
        })).collect());
    }
    report.sort_all_objects();
    Ok(report)
}
