use anarchitects_governance_core::{
    CORE_BUILT_IN_RULE_PACK_ID, EvaluationError, assessment, metrics, policy, signals,
};
use napi::{Env, Error, JsSyntaxError, Result, Status};
use napi_derive::napi;
use serde_json::{Value, json};

#[napi]
pub fn built_in_rule_pack_id() -> &'static str {
    CORE_BUILT_IN_RULE_PACK_ID
}

fn decode(input: &str) -> Result<Value> {
    serde_json::from_str(input).map_err(|error| Error::new(Status::InvalidArg, error.to_string()))
}

fn array<'a>(input: &'a Value, field: &str) -> Result<&'a Vec<Value>> {
    input[field].as_array().ok_or_else(|| {
        Error::new(
            Status::InvalidArg,
            format!("Expected an array for {field}."),
        )
    })
}

fn evaluation_error(env: Env, error: EvaluationError) -> Error {
    if error.name == "SyntaxError" {
        return JsSyntaxError::from(Error::from_reason(error.message))
            .into_unknown(env)
            .into();
    }
    let status = if error.name == "TypeError" {
        Status::InvalidArg
    } else {
        Status::GenericFailure
    };
    Error::new(status, error.message)
}

#[napi]
pub fn assessment_workspace(env: Env, input: String) -> Result<String> {
    Ok(assessment::assessment_workspace(&decode(&input)?)
        .map_err(|error| evaluation_error(env, error))?
        .to_string())
}

#[napi]
pub fn evaluate_policies(env: Env, input: String) -> Result<String> {
    let data = decode(&input)?;
    let violations = policy::evaluate_policies(&data["workspace"], &data["profile"])
        .map_err(|error| evaluation_error(env, error))?;
    Ok(json!(violations).to_string())
}

#[napi]
pub fn assess_policy(env: Env, input: String) -> Result<String> {
    let data = decode(&input)?;
    Ok(assessment::assess_policy(&data, &data["workspace"])
        .map_err(|error| evaluation_error(env, error))?
        .to_string())
}

#[napi]
pub fn assessment_signals(env: Env, input: String) -> Result<String> {
    let data = decode(&input)?;
    let signals =
        assessment::indexed_assessment_signals(&data, &data["workspace"], &data["application"])
            .map_err(|error| evaluation_error(env, error))?;
    Ok(json!(signals).to_string())
}

#[napi]
pub fn graph_signals(input: String) -> Result<String> {
    let data = decode(&input)?;
    Ok(json!(signals::graph_signals(
        &data["snapshot"],
        &data["options"]["allowedDomainDependencies"]
    ))
    .to_string())
}

#[napi]
pub fn conformance_signals(input: String) -> Result<String> {
    Ok(json!(signals::indexed_conformance_signals(&decode(&input)?)).to_string())
}

#[napi]
pub fn policy_signals(input: String) -> Result<String> {
    let data = decode(&input)?;
    Ok(json!(signals::indexed_policy_signals(
        array(&data, "violations")?,
        data["createdAt"].as_str().unwrap_or_default()
    ))
    .to_string())
}

#[napi]
pub fn merge_assessment_signals(input: String) -> Result<String> {
    let data = decode(&input)?;
    Ok(json!(signals::merged_signal_indices(array(&data, "signals")?)).to_string())
}

#[napi]
pub fn assessment_measurements(input: String) -> Result<String> {
    let data = decode(&input)?;
    Ok(json!(metrics::calculate_metrics(
        &data["workspace"],
        array(&data, "signals")?,
        &data["profile"]
    ))
    .to_string())
}

#[napi]
pub fn report_indices(input: String) -> Result<String> {
    let data = decode(&input)?;
    Ok(json!(assessment::report_indices(
        array(&data, "records")?,
        data["reportType"].as_str().unwrap_or_default(),
        data["metric"] == true
    ))
    .to_string())
}

#[napi]
pub fn top_groups(input: String) -> Result<String> {
    let data = decode(&input)?;
    Ok(json!(assessment::top_groups(
        array(&data, "signals")?,
        data["issuesOnly"] == true
    ))
    .to_string())
}

#[napi]
pub fn signal_breakdown(input: String) -> Result<String> {
    Ok(assessment::signal_breakdown(array(&decode(&input)?, "signals")?).to_string())
}

#[napi]
pub fn metric_breakdown(input: String) -> Result<String> {
    Ok(assessment::metric_breakdown(array(&decode(&input)?, "measurements")?).to_string())
}

#[napi]
pub fn calculate_health(input: String) -> Result<String> {
    let data = decode(&input)?;
    Ok(metrics::calculate_health(
        array(&data, "measurements")?,
        &data["weights"],
        &data["thresholds"],
        &data["explain"],
    )
    .to_string())
}

#[napi]
pub fn recommendations(input: String) -> Result<String> {
    let data = decode(&input)?;
    Ok(json!(metrics::recommendations(
        array(&data, "violations")?,
        array(&data, "measurements")?
    ))
    .to_string())
}

#[napi]
pub fn finish_assessment(input: String) -> Result<String> {
    let data = decode(&input)?;
    let report = assessment::finish_assessment(
        &data,
        &data["workspace"],
        &data["application"],
        array(&data, "violations")?,
        array(&data, "signals")?,
        array(&data, "measurements")?,
    );
    Ok(report.to_string())
}
