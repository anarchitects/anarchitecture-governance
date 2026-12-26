//! Stdio entry point for the dbt integration. agov owns policy, scoring and exits.
use anarchitects_governance_dbt::{extract, interpret};
use serde_json::{Value, json};
use std::{io, path::Path};

const PROTOCOL: &str = "agov.integration/1";

fn main() {
    let request: Value =
        serde_json::from_reader(io::BufReader::new(io::stdin().lock())).unwrap_or_default();
    let mut response =
        json!({"protocol":PROTOCOL,"adapter":"dbt","operation":request["operation"]});
    match dispatch(&request) {
        Ok(result) => response["result"] = result,
        Err(error) => response["error"] = error,
    }
    println!("{response}");
}

fn invalid(message: &str) -> Value {
    json!({"code":"invalid_config","message":message})
}

fn dispatch(request: &Value) -> Result<Value, Value> {
    if request["protocol"] != PROTOCOL || request["adapter"] != "dbt" {
        return Err(invalid("Expected agov.integration/1 for dbt."));
    }
    let input = &request["input"];
    if !input["options"].is_object() {
        return Err(invalid("Expected an options object."));
    }
    match request["operation"].as_str() {
        Some("extract") => load(input),
        Some("interpret") => findings(input),
        _ => Err(invalid("Expected extract or interpret.")),
    }
}

fn load(input: &Value) -> Result<Value, Value> {
    let absolute = |key: &str| {
        input[key]
            .as_str()
            .map(Path::new)
            .filter(|p| p.is_absolute())
            .ok_or_else(|| invalid("Expected absolute root and base paths."))
    };
    let base = absolute("base")?;
    let root = absolute("root")?;
    let mut options = input["options"].clone();
    let options = options.as_object_mut().unwrap();
    let mut paths = options.remove("paths").unwrap_or(json!({}));
    if options.keys().any(|key| key != "validationMode") {
        return Err(invalid(
            "Expected paths and validationMode in adapterOptions.dbt.",
        ));
    }
    let fields = paths
        .as_object()
        .ok_or_else(|| invalid("Expected an object in adapterOptions.dbt.paths."))?;
    if fields.keys().any(|key| {
        !matches!(
            key.as_str(),
            "projectDir"
                | "dbtProjectPath"
                | "manifestPath"
                | "catalogPath"
                | "runResultsPath"
                | "sourcesPath"
        )
    }) {
        return Err(invalid("Unsupported dbt artifact path option."));
    }
    if !fields.contains_key("projectDir") && !fields.contains_key("dbtProjectPath") {
        paths["projectDir"] = json!(root);
    }
    let adapter =
        extract(base, &json!({"paths":paths,"options":options})).map_err(|diagnostics| {
            let config = diagnostics.iter().any(|d| {
                matches!(
                    d["code"].as_str(),
                    Some(
                        "governance.dbt_adapter.invalid_validation_mode"
                            | "governance.dbt_adapter.missing_artifact_path"
                            | "governance.dbt_adapter.invalid_artifact_path"
                    )
                )
            });
            json!({"code":if config{"invalid_config"}else{"workspace_load_failed"},
            "message":diagnostics[0]["message"],"diagnostics":diagnostics})
        })?;
    // Match governance-runtime-dbt 0.1.8 defaults for partial profiles.
    Ok(json!({"adapterResult":adapter,"defaultProfile":{
        "name":"dbt","layers":["staging","intermediate","marts"],"allowedDomainDependencies":{},
        "rules":{"layer-boundary":{"enabled":false},"ownership-presence":{"enabled":false},
            "documentation-gap":{"enabled":false}},
        "ownership":{"required":true},"metrics":{},
        "health":{"statusThresholds":{"goodMinScore":85,"warningMinScore":70}}
    }}))
}

fn findings(input: &Value) -> Result<Value, Value> {
    let workspace = &input["workspace"];
    if !workspace["nodes"].is_array()
        || !workspace["relations"].is_array()
        || !input["profile"].is_object()
    {
        return Err(invalid("Expected a normalized workspace and profile."));
    }
    let c=interpret(workspace,&input["profile"],&input["options"]).map_err(|issues|
        json!({"code":"extension_failed","message":"Invalid dbt expansion.","diagnostics":issues}))?;
    // Only send additional classifications. The host retains the canonical graph.
    let mut classifications = json!({});
    for (before, after) in workspace["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .zip(c.workspace["nodes"].as_array().unwrap())
    {
        if before["classification"] != after["classification"]
            && let Some(id) = before["id"].as_str()
        {
            classifications[id] = after["classification"].clone();
        }
    }
    let capabilities=["diagnostic","recommendation"].map(|kind|{
        let id=format!("dbt-governance-{kind}s");
        json!({"id":format!("capability:governance:extension:dbt:{kind}-provider:{id}"),
            "source":"extension","data":{"technology":"dbt","category":format!("{kind}s"),"provider":{"id":id}}})
    });
    Ok(
        json!({"classifications":classifications,"diagnostics":c.diagnostics,"capabilities":capabilities,
        "violations":c.violations,"signals":c.signals,"measurements":c.measurements,"recommendations":c.recommendations}),
    )
}
