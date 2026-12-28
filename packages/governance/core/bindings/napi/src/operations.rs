use anarchitects_governance_core::{
    EvaluationError, architecture, assessment, composition, metrics, policy, signals,
};
use serde_json::{Value, json};

type Result<T> = std::result::Result<T, EvaluationError>;

fn invalid(error: impl ToString) -> EvaluationError {
    EvaluationError {
        name: "TypeError",
        message: error.to_string(),
    }
}

fn decode(input: &str) -> Result<Value> {
    serde_json::from_str(input).map_err(invalid)
}

fn array<'a>(input: &'a Value, field: &str) -> Result<&'a Vec<Value>> {
    input[field]
        .as_array()
        .ok_or_else(|| invalid(format!("Expected an array for {field}.")))
}

pub fn assessment_workspace(input: &str) -> Result<String> {
    Ok(assessment::assessment_workspace(&decode(input)?)?.to_string())
}

pub fn evaluate_policies(input: &str) -> Result<String> {
    let data = decode(input)?;
    let violations = policy::evaluate_policies(&data["workspace"], &data["profile"])?;
    Ok(json!(violations).to_string())
}

pub fn assess_policy(input: &str) -> Result<String> {
    let data = decode(input)?;
    Ok(assessment::assess_policy(&data, &data["workspace"])?.to_string())
}

pub fn assessment_signals(input: &str) -> Result<String> {
    let data = decode(input)?;
    let signals =
        assessment::indexed_assessment_signals(&data, &data["workspace"], &data["application"])?;
    Ok(json!(signals).to_string())
}

pub fn graph_signals(input: &str) -> Result<String> {
    let data = decode(input)?;
    Ok(json!(signals::graph_signals(
        &data["snapshot"],
        &data["options"]["allowedDomainDependencies"]
    ))
    .to_string())
}

pub fn conformance_signals(input: &str) -> Result<String> {
    Ok(json!(signals::indexed_conformance_signals(&decode(input)?)).to_string())
}

pub fn policy_signals(input: &str) -> Result<String> {
    let data = decode(input)?;
    Ok(json!(signals::indexed_policy_signals(
        array(&data, "violations")?,
        data["createdAt"].as_str().unwrap_or_default()
    ))
    .to_string())
}

pub fn merge_assessment_signals(input: &str) -> Result<String> {
    let data = decode(input)?;
    Ok(json!(signals::merged_signal_indices(array(&data, "signals")?)).to_string())
}

pub fn assessment_measurements(input: &str) -> Result<String> {
    let data = decode(input)?;
    Ok(json!(metrics::calculate_metrics(
        &data["workspace"],
        array(&data, "signals")?,
        &data["profile"]
    ))
    .to_string())
}

pub fn report_indices(input: &str) -> Result<String> {
    let data = decode(input)?;
    Ok(json!(assessment::report_indices(
        array(&data, "records")?,
        data["reportType"].as_str().unwrap_or_default(),
        data["metric"] == true
    ))
    .to_string())
}

pub fn top_groups(input: &str) -> Result<String> {
    let data = decode(input)?;
    Ok(json!(assessment::top_groups(
        array(&data, "signals")?,
        data["issuesOnly"] == true
    ))
    .to_string())
}

pub fn signal_breakdown(input: &str) -> Result<String> {
    Ok(assessment::signal_breakdown(array(&decode(input)?, "signals")?).to_string())
}

pub fn metric_breakdown(input: &str) -> Result<String> {
    Ok(assessment::metric_breakdown(array(&decode(input)?, "measurements")?).to_string())
}

pub fn calculate_health(input: &str) -> Result<String> {
    let data = decode(input)?;
    Ok(metrics::calculate_health(
        array(&data, "measurements")?,
        &data["weights"],
        &data["thresholds"],
        &data["explain"],
    )
    .to_string())
}

pub fn recommendations(input: &str) -> Result<String> {
    let data = decode(input)?;
    Ok(json!(metrics::recommendations(
        array(&data, "violations")?,
        array(&data, "measurements")?
    ))
    .to_string())
}

pub fn finish_assessment(input: &str) -> Result<String> {
    let data = decode(input)?;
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

// Versioned architecture inputs are data only. Keep validation, diagnostics,
// comparison and planning in the same Core operations used by native hosts.
pub fn assess_environment(input: &str) -> Result<String> {
    Ok(composition::assess_subject(&decode(input)?)?.to_string())
}

pub fn assess_architecture(input: &str) -> Result<String> {
    let data = decode(input)?;
    Ok(architecture::assess(&data["subject"], &data["plan"])?.to_string())
}

pub fn reconcile_architecture(input: &str) -> Result<String> {
    let data = decode(input)?;
    Ok(architecture::reconcile(&data["subject"], &data["plan"])?.to_string())
}

pub fn capture_architecture_baseline(input: &str) -> Result<String> {
    let data = decode(input)?;
    let snapshot =
        architecture::baseline_snapshot(&data["subject"], &data["plan"], &data["context"])?;
    serde_json::to_string(&snapshot).map_err(invalid)
}

pub fn compare_architecture_baselines(input: &str) -> Result<String> {
    let mut data = decode(input)?;
    let mut snapshot = |key: &str| {
        let value = data
            .get_mut(key)
            .ok_or_else(|| invalid(format!("Missing {key} baseline.")))?;
        serde_json::from_value(value.take()).map_err(invalid)
    };
    let before = snapshot("before")?;
    let after = snapshot("after")?;
    Ok(architecture::compare_baselines(&before, &after)?.to_string())
}

pub fn propose_remediation(input: &str) -> Result<String> {
    let data = decode(input)?;
    Ok(architecture::propose_remediation(&data["report"], &data["context"])?.to_string())
}
