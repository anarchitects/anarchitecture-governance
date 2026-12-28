mod planning;

use super::field;
use crate::input::list;
use serde_json::{Value, json};

fn cell(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.replace(char::is_control, " "),
        _ => v.to_string(),
    }
}

fn table(out: &mut Vec<String>, markdown: bool, title: &str, keys: &[&str], rows: &[Value]) {
    if rows.is_empty() {
        return;
    }
    out.push(String::new());
    if !title.is_empty() {
        out.push(if markdown {
            format!("## {title}\n")
        } else {
            title.to_owned()
        });
    }
    let mut grid = vec![keys.iter().map(|k| k.to_string()).collect::<Vec<_>>()];
    grid.extend(
        rows.iter()
            .map(|row| keys.iter().map(|key| cell(&row[key])).collect()),
    );
    let widths: Vec<_> = (0..keys.len())
        .map(|i| {
            if markdown {
                3
            } else {
                grid.iter()
                    .map(|r| r[i].chars().count())
                    .max()
                    .unwrap_or_default()
            }
        })
        .collect();
    grid.insert(1, widths.iter().map(|n| "-".repeat(*n)).collect());
    for row in grid {
        out.push(if markdown {
            format!(
                "| {} |",
                row.iter()
                    .map(|v| v
                        .replace('&', "&amp;")
                        .replace('<', "&lt;")
                        .replace('|', r"\|"))
                    .collect::<Vec<_>>()
                    .join(" | ")
            )
        } else {
            row.iter()
                .zip(&widths)
                .map(|(v, width)| format!("{v:width$}"))
                .collect::<Vec<_>>()
                .join("  ")
                .trim_end()
                .to_owned()
        });
    }
}

pub fn render(result: &Value, format: &str) -> String {
    if format == "json" {
        return format!("{result:#}");
    }
    if format == "github" {
        let out = vec![
            "# Review architecture gaps".into(),
            "\nAdvisory issue draft. Check ownership and evidence before filing. No actions were executed.".into(),
        ];
        return architecture_report(out, result, true).replace('@', "&#64;");
    }
    let markdown = format == "markdown";
    let mut out = vec![format!(
        "{}agov {}",
        if markdown { "# " } else { "" },
        field(result, "command")
    )];
    if matches!(field(result, "command"), "reconcile" | "explain" | "plan") {
        return architecture_report(out, result, false);
    }
    let data = result.get("assessment").unwrap_or(result);
    let mut summary = vec![];
    let mut add = |name: &str, value: &Value| {
        if !value.is_null() {
            summary.push(json!({"Field":name,"Value":value}));
        }
    };
    add("success", &result["success"]);
    add("workspace", &data["workspace"]["name"]);
    if data["profile"].is_string() {
        add("profile", &data["profile"]);
    }
    if let Some(obj) = result["summary"].as_object() {
        for (key, value) in obj {
            if !value.is_array() {
                add(key, value);
            }
        }
    } else {
        add("health score", &data["health"]["score"]);
        add("health grade", &data["health"]["grade"]);
        add("health status", &data["health"]["status"]);
        for (name, key) in [
            ("violation", "violations"),
            ("signal", "signals"),
            ("measurement", "measurements"),
            ("recommendation", "recommendations"),
        ] {
            add(&format!("{name} count"), &json!(list(&data[key]).len()));
        }
    }
    table(&mut out, markdown, "Summary", &["Field", "Value"], &summary);
    for (title, key, cols) in [
        ("Errors", "errors", &["path", "code", "message"][..]),
        ("Diagnostics", "diagnostics", &["source", "code", "message"]),
        (
            "Nodes",
            "nodes",
            &["id", "kind", "name", "root", "classification", "ownership"],
        ),
        (
            "Relations",
            "relations",
            &["id", "sourceNodeId", "targetNodeId", "kind"],
        ),
        (
            "Dependencies",
            "dependencies",
            &["sourceNodeId", "targetNodeId", "type", "sourceFile"],
        ),
        (
            "Measurements",
            "measurements",
            &["id", "name", "family", "score", "value", "unit"],
        ),
        (
            "Weakest Metrics",
            "summary/weakestMetrics",
            &["id", "name", "score"],
        ),
        (
            "Top Issues",
            "topIssues",
            &["severity", "type", "subjects", "count", "message"],
        ),
        (
            "Top Signals",
            "topSignals",
            &["severity", "source", "type", "subjects", "count", "message"],
        ),
        (
            "Violations",
            "violations",
            &["severity", "ruleId", "subjectId", "message"],
        ),
        (
            "Recommendations",
            "recommendations",
            &["priority", "title", "reason"],
        ),
    ] {
        table(
            &mut out,
            markdown,
            title,
            cols,
            list(data.pointer(&format!("/{key}")).unwrap_or(&Value::Null)),
        );
    }
    if result["command"] == "signals" {
        table(
            &mut out,
            markdown,
            "Signals",
            &["severity", "type", "source", "nodeId", "message"],
            list(&data["signals"]),
        );
    }
    table(
        &mut out,
        markdown,
        "Extension diagnostics",
        &["source", "code", "message"],
        list(&result["artifacts"]["extensionDiagnostics"]),
    );
    for owner in [
        &result["artifacts"],
        &result["adapter"],
        &result["workspace"],
    ] {
        table(
            &mut out,
            markdown,
            "Diagnostics",
            &["source", "code", "message"],
            list(&owner["diagnostics"]),
        );
    }
    out.join("\n")
}

// Architecture reports include arbitrary producer IDs and references. Escape
// Markdown link and code syntax in addition to the table's HTML/pipe escaping.
fn architecture_table(out: &mut Vec<String>, title: &str, keys: &[&str], rows: &[Value]) {
    let escaped: Vec<Value> = rows
        .iter()
        .map(|row| {
            let mut safe = json!({});
            for key in keys {
                let text = cell(&row[key])
                    .replace('\\', "\\\\")
                    .replace('[', "\\[")
                    .replace('`', "\\`");
                safe[key] = json!(text);
            }
            safe
        })
        .collect();
    table(out, true, title, keys, &escaped);
}

fn architecture_report(mut out: Vec<String>, result: &Value, draft: bool) -> String {
    let baseline = &result["baseline"];
    let gate = &result["gate"];
    let coverage = &result["coverage"];
    architecture_table(
        &mut out,
        "Whole plan",
        &[
            "Environment",
            "As of",
            "Baseline",
            "Revision",
            "Approval",
            "Rules",
            "Fail on",
            "Gate",
            "Exit",
        ],
        &[json!({
            "Environment":result["environmentId"], "As of":result["asOf"],
            "Baseline":baseline["id"], "Revision":baseline["revision"], "Approval":baseline["approvalId"],
            "Rules":result["ruleVersion"], "Fail on":gate["failOn"], "Gate":gate["status"],"Exit":gate["exitCode"]
        })],
    );
    let counts = [
        "outcomes",
        "requiredRealizations",
        "intent",
        "mapping",
        "capability",
        "verification",
    ]
    .map(|stage| {
        let values = coverage[stage]
            .as_object()
            .unwrap()
            .iter()
            .map(|(key, value)| format!("{key} {value}"))
            .collect::<Vec<_>>()
            .join(", ");
        json!({"Measure":stage, "Counts":values})
    });
    architecture_table(&mut out, "Coverage", &["Measure", "Counts"], &counts);
    architecture_table(
        &mut out,
        "Sources",
        &["workspaceId", "sourceId", "revision", "authority"],
        list(&result["sources"]),
    );
    if draft {
        planning::render(&mut out, result);
    }
    let mut outcomes = Vec::new();
    let mut trace = Vec::new();
    for row in list(&result[if draft { "findings" } else { "outcomes" }]) {
        let e = &row["expectation"];
        let evidence = &e["evidence"];
        outcomes.push(
            json!({"Expectation":e["id"],"Version":e["version"],"Predicate":e["predicate"]["kind"],
            "Status":row["status"],"Underlying":row["baseStatus"],"Category":row["category"],
            "Diagnostic":row["diagnostic"],"Reference":e["diagnosticRef"]}),
        );
        let mut add = |name: &str, value: &Value| {
            if !value.is_null() && value.as_array().is_none_or(|a| !a.is_empty()) {
                trace.push(json!({"Expectation":e["id"],"Field":name,"Value":value}));
            }
        };
        add("Intent", &e["source"]["reference"]);
        add("Required intent revision", &e["source"]["revision"]);
        add("Subject", &e["subject"]);
        add("Target", &e["predicate"]["target"]);
        add("Mapping", &e["mappingId"]);
        add("Link", &row["linkId"]);
        add("Implementation", &row["implementation"]);
        add("Mapping diagnostics", &row["mappingDiagnostics"]);
        add("Evidence record", &evidence["reference"]);
        add("Required producer", &evidence["sourceId"]);
        add("Required producer revision", &evidence["revision"]);
        add("Required evidence", &evidence["evidenceId"]);
        add(
            "Capability",
            &json!(format!(
                "{}@{}",
                field(evidence, "capabilityId"),
                field(evidence, "version")
            )),
        );
        add(
            "Observed revision",
            &row["observation"]["metadata"]["revision"],
        );
        add("Observed at", &row["observation"]["metadata"]["observedAt"]);
        add("Conclusion", &row["observation"]["metadata"]["conclusion"]);
        add("Relations", &row["relations"]);
        add("Gaps", &row["coverageGaps"]);
        add("Waiver", &e["waiver"]);
        if result["command"] != "plan" {
            add("Review suggestion", &row["hint"]);
        }
    }
    architecture_table(
        &mut out,
        "Outcomes",
        &[
            "Expectation",
            "Version",
            "Predicate",
            "Status",
            "Underlying",
            "Category",
            "Diagnostic",
            "Reference",
        ],
        &outcomes,
    );
    if result["command"] == "plan" && !draft {
        out.push("\nSuggestions only. No actions were executed.".into());
        planning::render(&mut out, result);
        architecture_table(
            &mut out,
            "Recommendations",
            &["diagnosticRef", "suggestion"],
            list(&result["recommendations"]),
        );
    }
    architecture_table(
        &mut out,
        "Trace",
        &["Expectation", "Field", "Value"],
        &trace,
    );
    out.join("\n")
}
