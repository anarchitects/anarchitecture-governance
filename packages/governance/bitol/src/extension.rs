use crate::{EXTENSION, VERSION};
use anarchitects_governance_core::CORE_BUILT_IN_RULE_PACK_ID;
use serde_json::{Value, json};

const POLICY: &str = "declared-team@1.0.0";
const RULE: &str = "ownership-presence";
const CORE_VERSION: &str = "0.0.3";

pub(super) fn profile() -> Value {
    json!({
        "name":POLICY, "layers":[], "allowedDomainDependencies":{},
        "ownership":{"required":true}, "metrics":{},
        "health":{"statusThresholds":{"goodMinScore":85,"warningMinScore":70}},
        "rules":{
            "domain-boundary":{"enabled":false}, "layer-boundary":{"enabled":false},
            "documentation-gap":{"enabled":false}
        }
    })
}

// Interpret only the fixed, applicable rule on the assets we just projected.
// The policy outcome and coverage of the source document are independent.
pub(super) fn attribute(assessment: &mut Value, as_of: &str) -> Result<(), String> {
    let nodes = assessment["workspace"]["nodes"]
        .as_array()
        .ok_or("Missing assessed nodes")?;
    let violations = assessment["violations"]
        .as_array()
        .ok_or("Missing policy results")?;
    let mut results = Vec::new();
    for node in nodes {
        let finding = violations
            .iter()
            .find(|v| v["ruleId"] == RULE && v["reference"]["nodeId"] == node["id"]);
        results.push(json!({
            "nodeId":node["id"], "subject":node["extensions"][EXTENSION]["data"],
            "evidenceId":node["evidence"][0]["id"],
            "outcome":if finding.is_some() {"failed"} else {"passed"},
            "findingId":finding.map(|v| &v["id"])
        }));
    }
    assessment["extensions"] = json!({(EXTENSION):{
        "extensionId":EXTENSION, "contractVersion":VERSION,
        "data":{
            "policy":POLICY, "ruleId":RULE,
            "rulePack":{"id":CORE_BUILT_IN_RULE_PACK_ID,"version":CORE_VERSION},
            "validator":{"id":"anarchitects-governance-core","version":CORE_VERSION},
            "assessedAt":as_of, "scope":"team.name", "coverage":"partial",
            "schemaValidation":"unsupported", "methodValidation":"unsupported",
            "results":results
        }
    }});
    Ok(())
}
