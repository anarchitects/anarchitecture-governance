//! Project the single Core result into the standalone CLI's report shapes.
mod inventory;
mod render;

use crate::input::list;
pub use inventory::inventory;
pub use render::render;
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn pick(v: &Value, keys: &[&str]) -> Value {
    keys.iter()
        .filter_map(|k| v.get(*k).map(|x| (k.to_string(), x.clone())))
        .collect()
}

fn field<'a>(row: &'a Value, key: &str) -> &'a str {
    let value = match key {
        "rule" => &row["ruleId"],
        "sourcePlugin" => &row["sourcePluginId"],
        "subject" => {
            return row["subjectId"]
                .as_str()
                .or(row["reference"]["relationId"].as_str())
                .or(row["reference"]["nodeId"].as_str())
                .unwrap_or("unknown");
        }
        "related" => {
            return list(&row["relatedNodeIds"])
                .iter()
                .find(|id| **id != row["nodeId"])
                .and_then(Value::as_str)
                .unwrap_or_default();
        }
        "domain" => {
            return row["classification"]["domain"]
                .as_str()
                .filter(|v| !v.is_empty())
                .or(row["classification"]["scope"].as_str())
                .unwrap_or_default();
        }
        "layer" => &row["classification"]["layer"],
        _ => &row[key],
    };
    value.as_str().unwrap_or_default()
}

fn counts(rows: &[Value], key: &str) -> Value {
    let mut counts = BTreeMap::new();
    for row in rows {
        let value = field(row, key);
        let label = if value.is_empty() && key == "sourcePlugin" {
            "none"
        } else {
            value
        };
        *counts.entry(label).or_insert(0usize) += 1;
    }
    Value::Array(
        counts
            .into_iter()
            .map(|(value, count)| json!({(key):value,"count":count}))
            .collect(),
    )
}

fn sort(rows: &mut [Value], keys: &[&str]) {
    rows.sort_by(|a, b| {
        keys.iter()
            .map(|k| field(a, k))
            .cmp(keys.iter().map(|k| field(b, k)))
    });
}

fn matches(row: &Value, filter: &Value, keys: &[&str]) -> bool {
    filter
        .as_str()
        .is_none_or(|s| keys.iter().any(|k| field(row, k) == s))
}

fn select(rows: &Value, filters: &Value, keys: &[&str]) -> Vec<Value> {
    list(rows)
        .iter()
        .filter(|v| keys.iter().all(|k| matches(v, &filters[k], &[k])))
        .cloned()
        .collect()
}

pub fn passes_policy(assessment: &Value) -> bool {
    !list(&assessment["violations"])
        .iter()
        .any(|v| v["severity"] == "error")
}

pub fn assessed(command: &str, artifacts: &Value, profile: &Value, filters: &Value) -> Value {
    let workspace = &artifacts["workspace"];
    let assessment = &artifacts["assessment"];
    if matches!(command, "assess" | "check") {
        let success = passes_policy(assessment);
        return json!({"command":command,"success":success,"assessment":assessment,
            "graph":pick(workspace,&["nodes","relations"]),
            "artifacts":pick(artifacts,&["capabilities","diagnostics","extensionDiagnostics"])});
    }
    let mut report = json!({
        "command": command,
        "workspace": pick(workspace,&["id","name","root"]),
        "profile": assessment["profile"]
    });
    if filters
        .as_object()
        .is_some_and(|o| o.values().any(|v| v != 0))
    {
        report["scope"] = json!({"mode":"filtered","filters":filters});
    }
    match command {
        "signals" => {
            let mut rows = select(
                &artifacts["signals"],
                filters,
                &["severity", "type", "source"],
            );
            sort(
                &mut rows,
                &[
                    "severity",
                    "source",
                    "type",
                    "nodeId",
                    "related",
                    "sourcePlugin",
                    "message",
                    "id",
                ],
            );
            severity_first(&mut rows);
            let mut summary = json!({
                "total": rows.len(),
                "bySource": counts(&rows,"source"),
                "byType": counts(&rows,"type"),
                "bySeverity": counts(&rows,"severity")
            });
            report["signalBreakdown"] = if report.get("scope").is_some() {
                summary.clone()
            } else {
                assessment["signalBreakdown"].clone()
            };
            summary["extensionSignalCount"] = json!(
                rows.iter()
                    .filter(|v| v["source"] == "extension" || v["sourcePluginId"].is_string())
                    .count()
            );
            report["summary"] = summary;
            report["signals"] = Value::Array(rows);
        }
        "violations" => {
            let mut rows = select(
                &artifacts["violations"],
                filters,
                &["severity", "rule", "category", "subject", "sourcePlugin"],
            );
            sort(
                &mut rows,
                &[
                    "rule",
                    "category",
                    "subject",
                    "message",
                    "sourcePlugin",
                    "id",
                ],
            );
            severity_first(&mut rows);
            report["summary"] = json!({
                "total": rows.len(),
                "bySeverity": counts(&rows,"severity"),
                "byRule": counts(&rows,"rule"),
                "bySubject": counts(&rows,"subject"),
                "byCategory": counts(&rows,"category"),
                "bySourcePlugin": counts(&rows,"sourcePlugin")
            });
            report["violations"] = Value::Array(rows);
        }
        "recommendations" => {
            let mut rows = select(&artifacts["recommendations"], filters, &["priority"]);
            let priorities = ["high", "medium", "low"];
            sort(&mut rows, &["id", "title", "reason"]);
            rows.sort_by_key(|r| priorities.iter().position(|p| r["priority"] == *p));
            let grouped = priorities.map(|priority| {
                let items: Vec<_> = rows
                    .iter()
                    .filter(|r| r["priority"] == priority)
                    .map(|r| pick(r, &["id", "title"]))
                    .collect();
                json!({"priority": priority, "recommendations": items})
            });
            let totals = grouped.each_ref().map(
                |g| json!({"priority":g["priority"],"count":list(&g["recommendations"]).len()}),
            );
            report["summary"] = json!({
                "total": rows.len(),
                "byPriority": totals,
                "groupedByPriority": grouped,
                "highestPriority": rows.first().map_or("none",|v|field(v,"priority"))
            });
            report["recommendations"] = Value::Array(rows);
        }
        "metrics" => {
            let mut rows = select(&artifacts["measurements"], filters, &["family"]);
            rows.retain(|v| matches(v, &filters["metric"], &["id", "name"]));
            sort(&mut rows, &["id", "name", "family"]);
            let mut weakest: Vec<_> = rows
                .iter()
                .map(|r| pick(r, &["id", "name", "score"]))
                .collect();
            weakest.sort_by(|a, b| {
                a["score"]
                    .as_f64()
                    .partial_cmp(&b["score"].as_f64())
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            if let Some(n) = filters["weakest"].as_u64() {
                weakest.truncate(n as usize);
            }
            let health = &assessment["health"];
            report["summary"] = json!({
                "healthScore": health["score"],
                "healthGrade": health["grade"],
                "healthStatus": health["status"],
                "measurementCount": rows.len(),
                "weakestMetrics": weakest,
                "metricFamilyCount": list(&assessment["metricBreakdown"]["families"]).len()
            });
            report["health"] = health.clone();
            report["health"]["thresholds"] = profile["health"]["statusThresholds"].clone();
            report["metricBreakdown"] = assessment["metricBreakdown"].clone();
            report["measurements"] = Value::Array(rows);
        }
        _ => unreachable!("only assessment commands reach this host"),
    }
    report
}

fn severity_first(rows: &mut [Value]) {
    rows.sort_by_key(|v| match field(v, "severity") {
        "error" => 0,
        "warning" => 1,
        _ => 2,
    });
}
