//! Use short, report-local labels for reading the graph. JSON retains exact IDs.
use super::{Value, architecture_table, cell, field, json, list};
use std::collections::BTreeMap;

pub(super) fn render(out: &mut Vec<String>, report: &Value) {
    let plan = &report["remediation"];
    let proposals = list(&plan["proposals"]);
    if proposals.is_empty() {
        out.push(
            "\nNo remediation proposed. Check coverage and waivers before concluding compliance."
                .into(),
        );
        return;
    }
    let mut labels = BTreeMap::new();
    for (i, p) in proposals.iter().enumerate() {
        labels.insert(field(p, "id"), format!("Action {}", i + 1));
    }
    for f in list(&report["findings"]) {
        let e = &f["expectation"];
        labels.insert(
            field(f, "id"),
            format!("{} v{}", field(e, "id"), field(e, "version")),
        );
    }
    let label = |id: &Value| labels[id.as_str().unwrap()].as_str();
    let names = |ids: &Value| list(ids).iter().map(label).collect::<Vec<_>>().join(", ");
    out.push("\n## Proposed interventions\n\nAction numbers are identifiers. Follow the review sequence where the order is known.".into());
    for p in proposals {
        out.push(format!(
            "\n### {} · {}\n\n{}",
            label(&p["id"]),
            field(p, "intervention"),
            field(p, "suggestion")
        ));
        if let Some(explanation) = p["hypothesis"]["explanation"].as_str() {
            out.push(format!("\n**Hypothesis** {explanation}"));
        }
        for review in list(&p["reviews"]) {
            out.push(format!(
                "\n**{}** {}",
                field(review, "kind"),
                field(review, "suggestion")
            ));
        }
        for request in list(&p["discovery"]) {
            out.push(format!("- {}", request.as_str().unwrap()));
        }
        let mut rows = vec![json!({"Field":"Findings","Value":names(&p["findingIds"])})];
        if !list(&p["requires"]).is_empty() {
            rows.push(json!({"Field":"Requires","Value":names(&p["requires"])}));
        }
        for key in ["owner", "weight", "impact", "unknowns"] {
            if !p[key].is_null() && !p[key].as_array().is_some_and(Vec::is_empty) {
                let value = match p[key].as_array() {
                    Some(items) => items.iter().map(cell).collect::<Vec<_>>().join(", "),
                    None => cell(&p[key]),
                };
                rows.push(json!({"Field":key,"Value":value}));
            }
        }
        for id in list(&p["findingIds"]) {
            let note = &plan["annotations"][id.as_str().unwrap()];
            if let Some(fields) = note.as_object() {
                for (key, value) in fields {
                    if list(&p["findingIds"]).len() == 1
                        && matches!(key.as_str(), "impact" | "owner" | "weight")
                    {
                        continue;
                    }
                    if key == "action" {
                        for (detail, v) in value.as_object().unwrap() {
                            let value = if detail == "location" {
                                format!(
                                    "{} / {} ({} at {})",
                                    field(v, "repository"),
                                    field(v, "path"),
                                    field(v, "sourceId"),
                                    field(v, "revision")
                                )
                            } else {
                                cell(v)
                            };
                            rows.push(
                                json!({"Field":format!("{} · {detail}",label(id)), "Value":value}),
                            );
                        }
                    } else {
                        rows.push(json!({"Field":format!("{} · {key}",label(id)), "Value":value}));
                    }
                }
            }
        }
        architecture_table(out, "", &["Field", "Value"], &rows);
    }
    let constraints: Vec<_> = list(&plan["constraints"]).iter().map(|edge|
        json!({"Before":label(&edge["before"]),"After":label(&edge["after"]),"Reason":edge["reason"]})
    ).collect();
    architecture_table(
        out,
        "Prerequisites",
        &["Before", "After", "Reason"],
        &constraints,
    );
    let steps: Vec<_> = list(&plan["steps"])
        .iter()
        .map(|s| {
            let items = if s["kind"] == "review" {
                &s["proposalIds"]
            } else {
                &s["findingIds"]
            };
            json!({"Step":s["kind"],"Scope":names(items),"Instruction":s["instruction"]})
        })
        .collect();
    architecture_table(
        out,
        "Review and verification sequence",
        &["Step", "Scope", "Instruction"],
        &steps,
    );
    let diagnostics: Vec<_> = list(&plan["diagnostics"]).iter().map(|d| {
        let scope = if d["proposalId"].is_string() { label(&d["proposalId"]).to_owned() } else { names(&d["proposalIds"]) };
        json!({"Diagnostic":d["code"],"Scope":scope,"Reason":cell(&d["reason"]),"Requires":names(&d["requires"])})
    }).collect();
    architecture_table(
        out,
        "Ordering diagnostics",
        &["Diagnostic", "Scope", "Reason", "Requires"],
        &diagnostics,
    );
}
