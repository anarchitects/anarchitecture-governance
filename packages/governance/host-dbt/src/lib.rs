//! Private binding shipped inside the Python host wheel.
use anarchitects_governance_runtime::{self as runtime, Integration};
use pyo3::{exceptions::PyValueError, prelude::*};
use serde_json::{Value, json};
use std::path::Path;

fn cancelled() -> bool {
    Python::attach(|py| py.check_signals().is_err())
}

fn assess(request: Value) -> Result<Value, runtime::Error> {
    let root = Path::new(request["root"].as_str().unwrap_or_default());
    let Some(integration) = Integration::resolve("dbt", &request, root, root)? else {
        return Ok(
            json!({"ok":false,"error":{"code":"adapter_not_found","message":"Set AGOV_ADAPTER_DBT to an absolute executable path."}}),
        );
    };
    let integration = integration.with_cancellation(cancelled);
    let (workspace, defaults) = integration.load()?;
    let mut profile = request["profile"].clone();
    let issues =
        runtime::validate::prepare_profile(&mut profile, runtime::validated_defaults(defaults)?);
    if !issues.is_empty() {
        return Ok(
            json!({"ok":false,"error":{"code":"invalid_profile","message":"Invalid governance profile.","details":{"issues":issues}}}),
        );
    }
    let mut result = integration.assess(workspace, &profile, false)?;
    result["ok"] = json!(true);
    result["runtime"] = json!({"contractVersion":"1.0.0","packageName":runtime::PACKAGE,
        "version":runtime::VERSION,"protocol":runtime::PROTOCOL,"adapter":integration.id});
    Ok(result)
}

#[pyfunction]
fn check(py: Python<'_>, request: &str) -> PyResult<String> {
    let request =
        serde_json::from_str(request).map_err(|e| PyValueError::new_err(e.to_string()))?;
    Ok(py.detach(move || {
        assess(request)
            .unwrap_or_else(|e| {
                json!({"ok":false,"error":{
                    "code":e.code,"message":e.message,"details":e.details
                }})
            })
            .to_string()
    }))
}

#[pymodule]
fn _native(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(check, m)?)?;
    Ok(())
}
