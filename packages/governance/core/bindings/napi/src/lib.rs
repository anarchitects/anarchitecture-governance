//! One JSON boundary for the Node-API and WebAssembly hosts.
mod operations;

use anarchitects_governance_core::{CORE_BUILT_IN_RULE_PACK_ID, EvaluationError};
#[cfg(not(target_arch = "wasm32"))]
use napi::{Env, Error, JsSyntaxError, Status};
#[cfg(not(target_arch = "wasm32"))]
use napi_derive::napi;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

#[cfg(not(target_arch = "wasm32"))]
#[napi]
pub fn built_in_rule_pack_id() -> &'static str {
    CORE_BUILT_IN_RULE_PACK_ID
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen(js_name = builtInRulePackId)]
pub fn built_in_rule_pack_id() -> String {
    CORE_BUILT_IN_RULE_PACK_ID.into()
}

#[cfg(not(target_arch = "wasm32"))]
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

#[cfg(target_arch = "wasm32")]
fn evaluation_error(error: EvaluationError) -> JsValue {
    match error.name {
        "SyntaxError" => js_sys::SyntaxError::new(&error.message).into(),
        "TypeError" => js_sys::TypeError::new(&error.message).into(),
        _ => js_sys::Error::new(&error.message).into(),
    }
}

macro_rules! export {
    ($operation:ident, $name:ident) => {
        #[cfg(not(target_arch = "wasm32"))]
        #[napi]
        pub fn $operation(env: Env, input: String) -> napi::Result<String> {
            operations::$operation(&input).map_err(|error| evaluation_error(env, error))
        }

        #[cfg(target_arch = "wasm32")]
        #[wasm_bindgen(js_name = $name)]
        pub fn $operation(input: &str) -> Result<String, JsValue> {
            operations::$operation(input).map_err(evaluation_error)
        }
    };
}

export!(assessment_workspace, assessmentWorkspace);
export!(evaluate_policies, evaluatePolicies);
export!(assess_policy, assessPolicy);
export!(assessment_signals, assessmentSignals);
export!(graph_signals, graphSignals);
export!(conformance_signals, conformanceSignals);
export!(policy_signals, policySignals);
export!(merge_assessment_signals, mergeAssessmentSignals);
export!(assessment_measurements, assessmentMeasurements);
export!(report_indices, reportIndices);
export!(top_groups, topGroups);
export!(signal_breakdown, signalBreakdown);
export!(metric_breakdown, metricBreakdown);
export!(calculate_health, calculateHealth);
export!(recommendations, recommendations);
export!(finish_assessment, finishAssessment);
export!(assess_environment, assessEnvironment);
export!(assess_architecture, assessArchitecture);
export!(reconcile_architecture, reconcileArchitecture);
export!(capture_architecture_baseline, captureArchitectureBaseline);
export!(compare_architecture_baselines, compareArchitectureBaselines);
export!(propose_remediation, proposeRemediation);
