use super::*;
use crate::CONTRACT_VERSION;

fn issue(code: &str, path: &str, message: &str) -> Value {
    json!({"code":format!("dbt.expansion.{code}"),"severity":"error","message":message,"path":path})
}
fn ids(v: &Value) -> bool {
    v.as_array()
        .is_some_and(|a| a.iter().all(|v| !text(v).trim().is_empty()))
}

/// Validate one versioned dbt expansion, using paths relative to its envelope.
pub fn validate_expansion(envelope: &Value) -> Vec<Value> {
    if envelope.is_null() {
        return vec![issue(
            "missing",
            "",
            "dbt governance model expansion is missing.",
        )];
    }
    let mut issues = vec![];
    if envelope["extensionId"] != EXTENSION_ID {
        issues.push(issue(
            "invalid_extension_id",
            "/extensionId",
            "dbt governance model expansion must use the dbt extension id.",
        ));
    }
    if envelope["contractVersion"] != CONTRACT_VERSION {
        issues.push(issue(
            "unsupported_contract_version",
            "/contractVersion",
            "dbt governance model expansion contractVersion is not supported.",
        ));
    }
    let data = &envelope["data"];
    if !data.is_object() {
        issues.push(issue(
            "invalid_data",
            "/data",
            "dbt governance model expansion data must be an object.",
        ));
        return issues;
    }
    if data["technology"] != "dbt" {
        issues.push(issue(
            "invalid_technology",
            "/data/technology",
            "dbt governance model expansion technology must be \"dbt\".",
        ));
    }
    let mut enumeration = |field: &str, values: &[&str]| {
        if !values.contains(&text(&data[field])) {
            issues.push(issue(
                "invalid_enum_value",
                &format!("/data/{field}"),
                &format!("Expected one of {}.", values.join(", ")),
            ));
        }
    };
    enumeration(
        "kind",
        &["workspace", "node", "relation", "runtime-context"],
    );
    let records: &[&str] = match text(&data["kind"]) {
        "workspace" => &["project", "artifactPaths", "manifest"],
        "node" => {
            enumeration("nodeKind", &["project", "resource", "unknown"]);
            &[
                "project",
                "identity",
                "resource",
                "relation",
                "validation",
                "documentation",
            ]
        }
        "relation" => {
            enumeration(
                "relationKind",
                &[
                    "lineage",
                    "exposes",
                    "tests",
                    "dependency",
                    "uses-package",
                    "unknown",
                ],
            );
            &["source", "target", "lineage"]
        }
        "runtime-context" => &["config"],
        _ => &[],
    };
    for &field in records {
        if data.get(field).is_some_and(|v| !v.is_object()) {
            issues.push(issue(
                "invalid_record",
                &format!("/data/{field}"),
                "Expected an object when present.",
            ));
        }
    }
    for (kind, field) in [
        ("workspace", "projectNodeIds"),
        ("runtime-context", "expectedFacts"),
    ] {
        if data["kind"] == kind && data.get(field).is_some_and(|v| !ids(v)) {
            issues.push(issue(
                "invalid_string_array",
                &format!("/data/{field}"),
                "Expected a non-empty string array when present.",
            ));
        }
    }
    if data["kind"] == "workspace" {
        for field in ["testEvidence", "semanticResources"] {
            let Some(entries) = data.get(field) else {
                continue;
            };
            if !entries.is_array() || list(entries).iter().any(|entry| !entry.is_object()) {
                issues.push(issue(
                    "invalid_array",
                    &format!("/data/{field}"),
                    "Expected an array of objects.",
                ));
                continue;
            }
            for (index, entry) in list(entries).iter().enumerate() {
                let valid = ["uniqueId", "name", "packageName", "resourceType"]
                    .iter()
                    .all(|k| !text(&entry[*k]).trim().is_empty())
                    && if field == "testEvidence" {
                        entry["resourceType"] == "test" && ids(&entry["targetNodeIds"])
                    } else {
                        matches!(text(&entry["role"]), "consumer-context" | "semantic-asset")
                            && ids(&entry["dependsOnNodeIds"])
                            && entry["payload"].is_object()
                    };
                if !valid {
                    issues.push(issue(
                        "incomplete_evidence",
                        &format!("/data/{field}/{index}"),
                        "Incomplete dbt workspace evidence.",
                    ));
                }
            }
        }
    }
    issues
}

pub(super) fn validate_workspace(workspace: &Value) -> Result<(), Vec<Value>> {
    let mut issues = vec![];
    let versioned = workspace["extensions"].get(EXTENSION_ID).is_some();
    let mut check = |carrier: &Value, kind: &str, path: &str| {
        let prefix = format!("{path}/extensions/{EXTENSION_ID}");
        let Some(envelope) = carrier["extensions"].get(EXTENSION_ID) else {
            // Legacy metadata and other technologies may coexist with dbt data.
            // A missing native payload must not be interpreted as a negative fact.
            let dbt_node = kind == "node"
                && (carrier["technology"] == "dbt" || carrier["sourceSystem"] == "dbt");
            let dbt_relation = kind == "relation" && text(&carrier["id"]).starts_with("dbt:");
            if versioned && (dbt_node || dbt_relation) && !carrier["metadata"]["dbt"].is_object() {
                issues.push(issue(
                    "missing",
                    &prefix,
                    "dbt governance model expansion is missing.",
                ));
            }
            return;
        };
        let mut errors = validate_expansion(envelope);
        if errors.is_empty() && envelope["data"]["kind"] != kind {
            errors.push(issue(
                "invalid_carrier",
                "/data/kind",
                &format!("Expected a dbt {kind} expansion."),
            ));
        }
        for mut error in errors {
            error["path"] = json!(format!("{prefix}{}", text(&error["path"])));
            issues.push(error);
        }
    };
    check(workspace, "workspace", "");
    for (key, kind) in [("nodes", "node"), ("relations", "relation")] {
        for (i, item) in list(&workspace[key]).iter().enumerate() {
            check(item, kind, &format!("/{key}/{i}"));
        }
    }
    for key in ["nodes", "relations"] {
        if !workspace[key].is_array() {
            issues.push(issue(
                "invalid_array",
                &format!("/{key}"),
                "Expected a normalized Core workspace.",
            ));
        }
    }
    if issues.is_empty() {
        Ok(())
    } else {
        Err(issues)
    }
}
