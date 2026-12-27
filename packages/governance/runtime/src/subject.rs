use crate::{Error, Result, validate};
use anarchitects_governance_core::{architecture, composition};
use serde_json::{Value, json};

/// Assess one workspace or one version 1 environment with Core's built-in policy.
///
/// Pass a `workspace` or `workspaceAdapterResult` with its resolved `profile` and
/// existing assessment options. For an `environment`, only inventories with an
/// explicit `profile` receive a local assessment. Coverage is independent of policy.
/// Registered integrations still use [`crate::Integration::assess`] for interpretation.
pub fn assess_subject(mut request: Value) -> Result<Value> {
    let invalid = || {
        Error::new(
            "invalid_config",
            "Supply one workspace or workspaceAdapterResult with a profile, or only an environment.",
        )
    };
    let fields = request.as_object().ok_or_else(invalid)?;
    if fields.contains_key("environment") {
        if fields.len() != 1 {
            return Err(invalid());
        }
        validate_environment(&mut request["environment"])?;
    } else {
        match (
            fields.get("workspace"),
            fields.get("workspaceAdapterResult"),
        ) {
            (Some(workspace), None) | (None, Some(workspace)) if workspace.is_object() => {}
            _ => return Err(invalid()),
        };
        let issues = validate::profile(&mut request["profile"]);
        if !issues.is_empty() {
            return Err(Error::new("invalid_profile", "Invalid governance profile.")
                .details(json!({"issues":issues})));
        }
    }
    composition::assess_subject(&request)
        .map_err(|error| Error::new("invalid_config", error.to_string()))
}

/// Apply the same inventory profile checks as [`assess_subject`] before
/// reconciling a resolved environment with a Core architecture plan.
pub fn reconcile_environment(mut environment: Value, plan: &Value) -> Result<Value> {
    validate_environment(&mut environment)?;
    let mut request = json!({});
    request["environment"] = environment;
    architecture::reconcile(&request, plan)
        .map_err(|error| Error::new("invalid_config", error.to_string()))
}

fn validate_environment(environment: &mut Value) -> Result<()> {
    if environment.get("profile").is_some() {
        return Err(Error::new(
            "invalid_config",
            "Select profiles on individual inventories.",
        ));
    }
    if let Some(inventories) = environment
        .get_mut("inventories")
        .and_then(Value::as_array_mut)
    {
        validate_inventories(inventories)?;
    }
    Ok(())
}

fn validate_inventories(inventories: &mut [Value]) -> Result<()> {
    // Report the same offending workspace regardless of the producer order.
    fn key(member: &Value) -> (Option<&str>, Option<&str>) {
        (
            member["workspace"]["id"].as_str(),
            member["sourceId"].as_str(),
        )
    }
    let mut selected: Vec<_> = inventories
        .iter_mut()
        .filter(|member| member.get("profile").is_some())
        .collect();
    selected.sort_by(|a, b| key(a).cmp(&key(b)));
    for member in selected {
        let issues = validate::check_profile(&mut member["profile"], false);
        if !issues.is_empty() {
            return Err(
                Error::new("invalid_profile", "Invalid inventory profile.").details(json!({
                    "workspaceId": member["workspace"]["id"],
                    "sourceId": member["sourceId"],
                    "issues": issues,
                })),
            );
        }
    }
    Ok(())
}
