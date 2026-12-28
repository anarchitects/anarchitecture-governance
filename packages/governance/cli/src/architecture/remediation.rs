//! Only a reviewed, explicitly selected file may add intervention details.
//! Core still resolves finding IDs, hypotheses, weights and prerequisites.
use super::invalid;
use crate::{Failure, Result, input::list};
use anarchitects_governance_core::architecture::propose_remediation;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::{fs, path::Path};

fn text(v: &Value) -> bool {
    v.as_str()
        .is_some_and(|s| !s.trim().is_empty() && !s.contains(char::is_control))
}

fn validate_action(action: &Value) -> Result<()> {
    let fields = action
        .as_object()
        .filter(|o| !o.is_empty())
        .ok_or_else(|| invalid("Expected a nonempty action object."))?;
    for (key, value) in fields {
        let valid = match key.as_str() {
            "severity" | "criticality" | "effort" => text(value),
            "confidence" => value.as_f64().is_some_and(|n| (0.0..=1.0).contains(&n)),
            "review" => matches!(
                value.as_str(),
                Some("release-deployment" | "exception-review")
            ),
            "location" => {
                value.as_object().is_some_and(|o| o.len() == 3)
                    && ["repository", "path", "workspaceId"]
                        .iter()
                        .all(|k| text(&value[k]))
                    && value["path"].as_str().is_some_and(|path| {
                        !path.contains(['\\', ':'])
                            && path.split('/').all(|s| !matches!(s, "" | "." | ".."))
                    })
            }
            _ => false,
        };
        if !valid {
            return Err(invalid(format!(
                "Invalid remediation action field {key:?}."
            )));
        }
    }
    Ok(())
}

fn context(report: &Value, path: &Path) -> Result<(Value, BTreeMap<String, Value>)> {
    let bytes = fs::read(path).map_err(|e| {
        Failure::new(3, "context_load_failed", e.to_string()).details(json!({"filePath":path}))
    })?;
    let mut input: Value = serde_json::from_slice(&bytes)
        .map_err(|e| Failure::new(2, "invalid_json", format!("{}: {e}", path.display())))?;
    let fields = input
        .as_object_mut()
        .ok_or_else(|| invalid("Expected a remediation context object."))?;
    let mut sources = fields.remove("sources").unwrap_or_default();
    if let Some(items) = sources.as_array_mut() {
        items.sort_by(|a, b| a["workspaceId"].as_str().cmp(&b["workspaceId"].as_str()));
    }
    if fields.remove("baseline").as_ref() != Some(&report["baseline"])
        || sources != report["sources"]
    {
        return Err(invalid(
            "Review context must match the current baseline and all source revisions.",
        ));
    }
    let mut actions = BTreeMap::new();
    if let Some(notes) = fields.get_mut("annotations").and_then(Value::as_object_mut) {
        for (id, note) in notes {
            if let Some(action) = note.as_object_mut().and_then(|n| n.remove("action")) {
                validate_action(&action)?;
                actions.insert(id.clone(), action);
            }
        }
    }
    Ok((input, actions))
}

pub(super) fn plan(report: &Value, path: Option<&Path>) -> Result<Value> {
    let (input, mut actions) = match path {
        Some(file) => context(report, file)?,
        None => (json!({"version":1}), BTreeMap::new()),
    };
    let mut plan = propose_remediation(report, &input).map_err(|e| invalid(e.message))?;
    // The full facts already live on the enclosing report.
    for key in [
        "findings",
        "mappings",
        "sources",
        "coverage",
        "environmentId",
        "asOf",
        "ruleVersion",
    ] {
        plan.as_object_mut().unwrap().remove(key);
    }
    let findings: BTreeMap<_, _> = list(&report["findings"])
        .iter()
        .map(|f| (f["id"].as_str().unwrap(), f))
        .collect();
    for proposal in plan["proposals"].as_array_mut().unwrap() {
        let mut discovery = Vec::new();
        if proposal["owner"].is_null() {
            discovery.push("Confirm the accountable owner.");
        }
        if proposal["hypothesis"].is_null() {
            discovery.push("Investigate the cause before deciding on a change.");
        }
        let mut located = false;
        let mut reviews = Vec::new();
        for id in list(&proposal["findingIds"]) {
            let id = id.as_str().unwrap();
            let Some(action) = actions.get_mut(id) else {
                continue;
            };
            let finding = findings[id];
            if let Some(review) = action.get("review") {
                if finding["status"] != "violated"
                    || proposal["intervention"] == "architecture-review"
                {
                    return Err(invalid(
                        "Additional reviews require a verified violation with current intent.",
                    ));
                }
                let suggestion = if review == "release-deployment" {
                    "Compare the deployed artifact and release configuration with the intended revision before proposing a rollout."
                } else {
                    "Ask the exception authority to review scope, risk and expiry. The finding remains open."
                };
                reviews.push(
                    json!({"findingId":id,"kind":review,"suggestion":suggestion,"executed":false}),
                );
            }
            if let Some(location) = action.get_mut("location") {
                let workspace = &location["workspaceId"];
                let expected = match proposal["intervention"].as_str() {
                    Some("architecture-review") => {
                        &finding["expectation"]["subject"]["workspaceId"]
                    }
                    Some("implementation") => &finding["implementation"]["workspaceId"],
                    Some("evidence-collection") => {
                        &finding["expectation"]["evidence"]["reference"]["workspaceId"]
                    }
                    _ => {
                        return Err(invalid(
                            "Resolve the mapping or cause before attaching a file location.",
                        ));
                    }
                };
                let source = list(&report["sources"])
                    .iter()
                    .find(|s| s["workspaceId"] == *workspace && workspace == expected)
                    .ok_or_else(|| {
                        invalid(
                            "Intervention location must identify the relevant source workspace.",
                        )
                    })?;
                location["revision"] = source["revision"].clone();
                location["sourceId"] = source["sourceId"].clone();
                located = true;
            }
        }
        if !located {
            discovery.push("Locate the intervention in the reviewed sources.");
        }
        proposal["reviews"] = Value::Array(reviews);
        proposal["discovery"] = json!(discovery);
    }
    for (id, action) in actions {
        plan["annotations"][id]["action"] = action;
    }
    Ok(plan)
}
