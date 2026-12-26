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
    out.push(if markdown {
        format!("## {title}\n")
    } else {
        title.to_owned()
    });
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
    let markdown = format == "markdown";
    let mut out = vec![format!(
        "{}agov {}",
        if markdown { "# " } else { "" },
        field(result, "command")
    )];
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
