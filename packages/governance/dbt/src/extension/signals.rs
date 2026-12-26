use super::*;
use chrono::{DateTime, SecondsFormat};
use std::collections::HashMap;

fn timestamp(options: &Value) -> String {
    ["createdAt", "extractedAt", "analysisTimestamp"]
        .iter()
        .map(|k| text(&options[*k]))
        .find(|s| !s.trim().is_empty())
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|v| v.to_utc().to_rfc3339_opts(SecondsFormat::Millis, true))
        .unwrap_or_else(|| "1970-01-01T00:00:00.000Z".into())
}

pub(super) fn build(graph: &Graph, diagnostics: &[Value], options: &Value) -> Vec<Value> {
    let mut by_node: HashMap<&str, Vec<&Value>> = HashMap::new();
    for d in diagnostics {
        by_node
            .entry(text(&d["reference"]["nodeId"]))
            .or_default()
            .push(d);
    }
    let mut out = vec![];
    for n in &graph.nodes {
        let refs = by_node.get(n.id).map(Vec::as_slice).unwrap_or_default();
        resource(&mut out, n, refs);
    }
    for edge in graph.edges() {
        dependency(&mut out, &edge, &graph.layers);
    }
    let time = timestamp(options);
    for signal in &mut out {
        signal["createdAt"] = json!(time);
        signal["source"] = json!("extension");
        signal["sourcePluginId"] = json!(EXTENSION_ID);
    }
    out.sort_by(|a, b| text(&a["id"]).cmp(text(&b["id"])));
    out.dedup_by(|a, b| a["id"] == b["id"]);
    out
}

fn resource(out: &mut Vec<Value>, n: &Node, diagnostics: &[&Value]) {
    let id = n.id;
    let mut emit = |kind: &str,
                    category: &str,
                    severity: &str,
                    message: String,
                    extra: &[&str],
                    mut meta: Value| {
        let identity = match kind {
            "contract-missing-for-public-model-candidate" => "contract-missing",
            k => k.trim_end_matches("-candidate"),
        };
        let mut parts = vec![identity, id];
        parts.extend_from_slice(extra);
        meta["code"] = json!(format!("DBT_{}", kind.replace('-', "_").to_uppercase()));
        meta["governanceNodeId"] = json!(id);
        if !n.unique.is_empty() {
            meta["dbtUniqueId"] = json!(n.unique);
        }
        if matches!(kind, "layer-resolved" | "owner-missing") {
            meta["diagnosticCodes"] =
                json!(diagnostics.iter().map(|d| &d["code"]).collect::<Vec<_>>());
            meta["relatedDiagnosticIds"] =
                json!(diagnostics.iter().map(|d| &d["id"]).collect::<Vec<_>>());
        }
        let ty = if kind == "owner-missing" {
            "ownership-gap".into()
        } else {
            format!("dbt-{kind}")
        };
        out.push(
            json!({"id":stable_id("signal",&parts),"type":ty,"nodeId":id,"relatedNodeIds":[id],
            "severity":severity,"category":category,"message":message,"metadata":meta}),
        );
    };
    for (field, key, fact) in [
        ("layer", "sourceLayer", &n.layer),
        ("domain", "sourceDomain", &n.domain),
        ("owner", "sourceOwner", &n.owner),
    ] {
        if field == "owner" && !n.coverage() {
            continue;
        }
        if let Some(value) = fact.value() {
            emit(
                &format!("{field}-resolved"),
                if field == "owner" {
                    "ownership"
                } else {
                    "boundary"
                },
                "info",
                format!("Resolved dbt {field} \"{value}\" for {id}."),
                &[value],
                json!({(key):value,"resolutionStatus":"resolved"}),
            );
        }
    }
    if n.coverage() && n.owner.status() == "unresolved" {
        emit(
            "owner-missing",
            "ownership",
            "warning",
            format!("Owner metadata is missing for {id}."),
            &[],
            json!({"resolutionStatus":"unresolved"}),
        );
    }
    for (kind, key, label, fact, applies) in [
        (
            "description",
            "documentationPresent",
            "Documentation is",
            &n.docs,
            n.asset(),
        ),
        ("tests", "testsPresent", "Tests are", &n.tests, n.coverage()),
    ] {
        if applies && (fact.yes() || fact.missing()) {
            let (state, severity) = if fact.yes() {
                ("present", "info")
            } else {
                ("missing", "warning")
            };
            emit(
                &format!("{kind}-{state}"),
                "compliance",
                severity,
                format!("{label} {state} for {id}."),
                &[],
                json!({(key):fact.yes(),"resolutionStatus":fact.status()}),
            );
        }
    }
    if n.asset() && n.public && n.docs.missing() {
        emit(
            "public-model-undocumented-candidate",
            "compliance",
            "warning",
            format!("Public or governed dbt model {id} is undocumented."),
            &[],
            json!({"publicInterface":true,"documentationPresent":false,"resolutionStatus":n.docs.status()}),
        );
    }
    if n.coverage()
        && n.tests.missing()
        && let Some(level) = n.criticality.value()
        && matches!(level.to_ascii_lowercase().as_str(), "high" | "critical")
    {
        emit(
            "critical-model-without-tests-candidate",
            "compliance",
            "warning",
            format!("Critical dbt model {id} does not have tests."),
            &[level],
            json!({"criticality":level,"testsPresent":false,"resolutionStatus":n.tests.status()}),
        );
    }
    if n.contract_target() {
        if n.contract.yes() {
            emit(
                "contract-enabled",
                "compliance",
                "info",
                format!("Contract metadata is present for {id}."),
                &[],
                json!({"contractPresent":true,"resolutionStatus":"resolved"}),
            );
        } else if n.public && n.contract.missing() {
            emit(
                "contract-missing-for-public-model-candidate",
                "compliance",
                "warning",
                format!("Public or governed dbt model {id} does not expose contract metadata."),
                &[],
                json!({"publicInterface":true,"contractPresent":false,"resolutionStatus":n.contract.status()}),
            );
        }
    }
    if matches!(n.kind, "test" | "project") {
        return;
    }
    for (direction, key, count) in [("in", "fanIn", n.fan_in), ("out", "fanOut", n.fan_out)] {
        if count >= 3 {
            emit(
                &format!("high-fan-{direction}"),
                "structure",
                "warning",
                format!("dbt resource {id} has high fan-{direction} ({count})."),
                &[&count.to_string()],
                json!({(key):count,"threshold":3}),
            );
        }
    }
    let combined = n.fan_in + n.fan_out;
    if combined >= 5 {
        emit(
            "architectural-hotspot-candidate",
            "structure",
            "warning",
            format!("dbt resource {id} is an architectural hotspot candidate."),
            &[&n.fan_in.to_string(), &n.fan_out.to_string()],
            json!({"fanIn":n.fan_in,"fanOut":n.fan_out,"combinedFan":combined,"threshold":5}),
        );
    }
}

fn dependency(out: &mut Vec<Value>, edge: &Edge, layers: &[&str]) {
    let (a, b) = (edge.source, edge.target);
    let (src, dst) = (a.id, b.id);
    let key = edge.key();
    let mut emit = |kind: &str, category: &str, message: String, mut meta: Value| {
        let (ty, severity, unique) = match kind {
            "layer-dependency-detected" => ("structural-dependency".into(), "info", a.unique),
            "cross-domain-dependency-detected" => {
                ("cross-domain-dependency".into(), "warning", a.unique)
            }
            "shared-model-dependency-candidate" => (format!("dbt-{kind}"), "warning", b.unique),
            _ => (format!("dbt-{kind}"), "warning", a.unique),
        };
        meta["code"] = json!(format!("DBT_{}", kind.replace('-', "_").to_uppercase()));
        if !unique.is_empty() {
            meta["dbtUniqueId"] = json!(unique);
        }
        meta["dependencyKey"] = json!(key);
        meta["dependencyType"] = json!(edge.dependency_type());
        let slug = kind
            .trim_end_matches("-candidate")
            .trim_end_matches("-detected");
        out.push(
            json!({"id":stable_id("signal",&[slug,&key]),"type":ty,"nodeId":src,
            "relationId":edge.id,"relatedNodeIds":sorted([src,dst]),"relatedRelationIds":[edge.id],
            "severity":severity,"category":category,"message":message,"metadata":meta}),
        );
    };
    if let (Some(x), Some(y)) = (a.layer.value(), b.layer.value()) {
        let mut metadata = json!({"sourceLayer":x,"targetLayer":y});
        emit(
            "layer-dependency-detected",
            "dependency",
            format!("dbt layer dependency detected: {src} ({x}) -> {dst} ({y})."),
            metadata.clone(),
        );
        if let (Some(i), Some(j)) = (
            layers.iter().position(|v| *v == x),
            layers.iter().position(|v| *v == y),
        ) {
            metadata["layerOrder"] = json!(layers);
            if i < j {
                emit(
                    "layer-direction-candidate",
                    "boundary",
                    format!("dbt dependency {key} points from an earlier layer to a later layer."),
                    metadata.clone(),
                );
            }
            if i.abs_diff(j) > 1 {
                emit(
                    "layer-bypass-candidate",
                    "boundary",
                    format!("dbt dependency {key} skips an intermediate layer."),
                    metadata,
                );
            }
        }
    }
    if let (Some(x), Some(y)) = (a.domain.value(), b.domain.value()) {
        if x != y {
            let metadata = json!({"sourceDomain":x,"targetDomain":y});
            emit(
                "cross-domain-dependency-detected",
                "boundary",
                format!("Cross-domain dbt dependency detected: {src} ({x}) -> {dst} ({y})."),
                metadata.clone(),
            );
            if b.inbound_domains.len() >= 2 {
                emit(
                    "shared-model-dependency-candidate",
                    "boundary",
                    format!(
                        "dbt dependency target {dst} appears to be a shared model across domains."
                    ),
                    metadata,
                );
            }
        } else if let (Some(left), Some(right)) = (a.owner.value(), b.owner.value())
            && left != right
        {
            emit(
                "owner-inconsistent-candidate",
                "ownership",
                format!("dbt dependency {key} crosses inconsistent owners within domain \"{x}\"."),
                json!({"sourceDomain":x,"sourceOwner":left,"targetOwner":right}),
            );
        }
    }
}
