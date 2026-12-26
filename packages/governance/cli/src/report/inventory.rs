use super::{counts, field, matches, pick, sort};
use crate::input::list;
use serde_json::{Value, json};
use std::collections::{BTreeSet, HashMap, HashSet};

pub fn inventory(command: &str, workspace: &Value, filters: &Value) -> Value {
    let mut report = json!({"command":command,"workspace":pick(workspace,&["id","name","root"])});
    if command == "dependencies" {
        dependencies(&mut report, workspace, filters)
    } else {
        inspect(&mut report, workspace, filters)
    }
    report
}

fn distinct<'a>(rows: &'a [Value], key: &str) -> BTreeSet<&'a str> {
    rows.iter()
        .map(|r| field(r, key))
        .filter(|s| !s.is_empty())
        .collect()
}

fn inspect(report: &mut Value, workspace: &Value, filters: &Value) {
    let mut nodes: Vec<_> = list(&workspace["nodes"])
        .iter()
        .filter(|n| {
            matches(n, &filters["project"], &["id", "name"])
                && matches(n, &filters["domain"], &["domain"])
                && matches(n, &filters["layer"], &["layer"])
                && matches(n, &filters["type"], &["kind"])
        })
        .cloned()
        .collect();
    sort(&mut nodes, &["kind", "id"]);
    let ids = distinct(&nodes, "id");
    let mut relations: Vec<_> = list(&workspace["relations"])
        .iter()
        .filter(|r| {
            ids.contains(field(r, "sourceNodeId")) || ids.contains(field(r, "targetNodeId"))
        })
        .cloned()
        .collect();
    sort(
        &mut relations,
        &["kind", "sourceNodeId", "targetNodeId", "id"],
    );
    let covered = nodes
        .iter()
        .filter(|n| {
            !field(&n["ownership"], "team").is_empty()
                || !list(&n["ownership"]["contacts"]).is_empty()
        })
        .count();
    report["summary"] = json!({
        "workspaceName":workspace["name"],"nodeCount":nodes.len(),"relationCount":relations.len(),
        "distinctDomains":distinct(&nodes,"domain"),"distinctLayers":distinct(&nodes,"layer"),
        "distinctNodeKinds":distinct(&nodes,"kind"),"distinctRelationKinds":distinct(&relations,"kind"),
        "ownershipCoverage":{"covered":covered,"total":nodes.len(),"ratio":covered as f64/nodes.len().max(1) as f64}
    });
    let mut adapter = pick(workspace, &["capabilities", "metadata"]);
    adapter["id"] = json!("governance-cli:manual-workspace");
    adapter["diagnostics"] = json!(list(&workspace["diagnostics"]));
    report["adapter"] = adapter;
    report["nodes"] = Value::Array(nodes);
    report["relations"] = Value::Array(relations);
}

fn dependencies(report: &mut Value, workspace: &Value, filters: &Value) {
    let nodes: HashMap<_, _> = list(&workspace["nodes"])
        .iter()
        .map(|n| (field(n, "id"), n))
        .collect();
    let mut used = HashSet::new();
    let mut edges = Vec::new();
    for relation in list(&workspace["relations"])
        .iter()
        .filter(|r| r["kind"] == "dependency")
    {
        let source = nodes[field(relation, "sourceNodeId")];
        let target = nodes[field(relation, "targetNodeId")];
        let named = |node: &Value, key: &str| matches(node, &filters[key], &["id", "name"]);
        if !named(source, "source")
            || !named(target, "target")
            || !(named(source, "project") || named(target, "project"))
        {
            continue;
        }
        let mut edge = pick(relation, &["id", "kind", "sourceNodeId", "targetNodeId"]);
        let metadata = &relation["metadata"];
        edge["type"] = match field(metadata, "dependencyType") {
            t @ ("static" | "dynamic" | "implicit") => json!(t),
            _ => json!("unknown"),
        };
        if !matches(&edge, &filters["type"], &["type"]) {
            continue;
        }
        if !field(metadata, "sourceFile").is_empty() {
            edge["sourceFile"] = metadata["sourceFile"].clone();
        }
        for (node, key) in [(source, "sourceNodeName"), (target, "targetNodeName")] {
            used.insert(field(node, "id"));
            if !field(node, "name").is_empty() {
                edge[key] = node["name"].clone();
            }
        }
        edges.push(edge);
    }
    sort(&mut edges, &["sourceNodeId", "targetNodeId", "type", "id"]);
    let mut scoped: Vec<_> = used
        .iter()
        .map(|id| {
            let node = nodes[id];
            let mut row = pick(node, &["id", "kind", "name"]);
            if let Some(root) = node.get("root").or(node.get("path")) {
                row["root"] = root.clone();
            }
            row
        })
        .collect();
    sort(&mut scoped, &["name", "id"]);
    let ranking = |key: &str| {
        let mut rows:Vec<_>=list(&counts(&edges,key)).iter().map(|item|{
            let id=field(item,key);
            json!({"nodeId":id,"nodeName":nodes[id]["name"].as_str().unwrap_or(id),"count":item["count"]})
        }).collect();
        sort(&mut rows, &["nodeName", "nodeId"]);
        rows.sort_by_key(|row| std::cmp::Reverse(row["count"].as_u64()));
        rows
    };
    let incoming = ranking("targetNodeId");
    let outgoing = ranking("sourceNodeId");
    report["summary"] = json!({
        "byType": counts(&edges,"type"),
        "nodeCount": scoped.len(),
        "sourceNodeCount": outgoing.len(),
        "targetNodeCount": incoming.len(),
        "topIncoming": incoming,
        "topOutgoing": outgoing,
        "totalDependencies": edges.len()
    });
    report["nodes"] = Value::Array(scoped);
    report["dependencies"] = Value::Array(edges);
}
