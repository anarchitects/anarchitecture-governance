use super::*;
use std::collections::HashMap;

const LAYER: &str = "no-disallowed-layer-dependency";
const MART: &str = "no-mart-to-mart-dependency";
const CROSS: &str = "cross-domain-dependencies-require-approval";
const OWNER: &str = "critical-models-require-owner";
const TESTS: &str = "critical-models-require-tests";
const DOCS: &str = "public-models-require-description";
const CONTRACT: &str = "public-models-require-contract";

fn config<'a>(profile: &'a Value, rule: &str) -> &'a Value {
    &profile["rules"][format!("dbt/{rule}")]
}

fn allowed<'a>(graph: &'a Graph, layer: &str) -> Option<Vec<&'a str>> {
    if let Some(map) = config(graph.profile, LAYER)["options"].get("allowedUpstreamByLayer") {
        return map.get(layer).filter(|v| v.is_array()).map(strings);
    }
    let i = graph.layers.iter().position(|v| *v == layer)?;
    let choices = match layer {
        "staging" => vec!["staging"],
        "intermediate" => vec!["staging", "intermediate"],
        "marts" => vec!["intermediate", "marts"],
        _ => return Some(graph.layers[..=i].to_vec()),
    };
    Some(
        choices
            .into_iter()
            .filter(|v| graph.layers.contains(v))
            .collect(),
    )
}
fn approved(edge: &Edge, paths: &[&str]) -> bool {
    edge.source.approved
        || paths.is_empty()
        || paths.iter().any(|path| {
            let v = path
                .split('.')
                .fold(&edge.relation["metadata"], |v, k| &v[k]);
            v == true || matches!(text(v), "true" | "approved" | "yes")
        })
}

pub(super) fn evaluate(graph: &Graph, signals: &[Value], diagnostics: &[Value]) -> Vec<Value> {
    let mut out = vec![];
    let profile = graph.profile;
    let mut evidence: HashMap<&str, Vec<&Value>> = HashMap::new();
    for signal in signals {
        let subject = signal.get("relationId").unwrap_or(&signal["nodeId"]);
        evidence.entry(text(subject)).or_default().push(signal);
    }
    let mut codes_by_node: HashMap<&str, Vec<&Value>> = HashMap::new();
    for d in diagnostics {
        codes_by_node
            .entry(text(&d["reference"]["nodeId"]))
            .or_default()
            .push(&d["code"]);
    }
    let mut emit = |rule: &str,
                    subject: &str,
                    category: &str,
                    message: String,
                    hint: &str,
                    reference: Value,
                    mut details: Value,
                    codes: &[&str]| {
        let cfg = config(profile, rule);
        if cfg["enabled"] == false {
            return;
        }
        let severity = match text(&cfg["severity"]) {
            s @ ("info" | "warning" | "error") => s,
            _ if rule == LAYER => "error",
            _ => "warning",
        };
        let ids: Vec<_> = evidence
            .get(subject)
            .into_iter()
            .flatten()
            .filter(|s| codes.contains(&text(&s["metadata"]["code"])))
            .map(|s| &s["id"])
            .collect();
        details["supportingSignalIds"] = json!(ids);
        out.push(json!({"id":stable_id("violation",&[rule,subject]),"ruleId":format!("dbt/{rule}"),
            "subjectId":subject,"severity":severity,"category":category,"message":message,"details":details,
            "recommendation":hint,"reference":reference,"sourcePluginId":EXTENSION_ID}));
    };
    let marts = config(profile, MART)["options"]
        .get("martLayers")
        .map(strings)
        .unwrap_or_else(|| vec!["marts"]);
    let paths = config(profile, CROSS)["options"]
        .get("approvalMetadataPaths")
        .map(strings)
        .unwrap_or_else(|| {
            vec![
                "dbt.governance.crossDomainApproved",
                "dbt.lineage.crossDomainApproved",
                "dbt.lineage.approved",
            ]
        });
    for edge in graph.edges() {
        let (a, b) = (edge.source, edge.target);
        let (src, dst) = (a.id, b.id);
        let kind = &edge.relation["kind"];
        if let (Some(x), Some(y)) = (a.layer.value(), b.layer.value()) {
            if let Some(upstream) = allowed(graph, x)
                && !upstream.contains(&y)
            {
                emit(
                    LAYER,
                    edge.id,
                    "boundary",
                    format!("dbt layer dependency violation: {src} ({x}) depends on {dst} ({y})."),
                    "Refactor the dependency so the source layer only depends on configured upstream layers, or update the dbt rule configuration when intentional.",
                    reference(src, Some(&edge), true),
                    json!({"sourceLayer":x,"targetLayer":y,"dependencyType":kind,"allowedUpstreamLayers":upstream}),
                    &[
                        "DBT_LAYER_DEPENDENCY_DETECTED",
                        "DBT_LAYER_DIRECTION_CANDIDATE",
                    ],
                );
            }
            if marts.contains(&x) && marts.contains(&y) {
                emit(
                    MART,
                    edge.id,
                    "boundary",
                    format!("dbt mart-to-mart dependency detected: {src} depends on {dst}."),
                    "Refactor shared marts behind an intermediate or staging layer, or reconfigure mart layers when the architecture intentionally treats them differently.",
                    reference(src, Some(&edge), true),
                    json!({"sourceLayer":x,"targetLayer":y,"martLayers":marts,"dependencyType":kind}),
                    &["DBT_LAYER_DEPENDENCY_DETECTED"],
                );
            }
        }
        if let (Some(x), Some(y)) = (a.domain.value(), b.domain.value())
            && x != y
            && !approved(&edge, &paths)
        {
            emit(
                CROSS,
                edge.id,
                "boundary",
                format!(
                    "Cross-domain dbt dependency {src} ({x}) -> {dst} ({y}) has no approval metadata."
                ),
                "Add explicit approval metadata for intentional cross-domain dbt dependencies or refactor the dependency to remain within the domain boundary.",
                reference(src, Some(&edge), true),
                json!({"sourceDomain":x,"targetDomain":y,"checkedApprovalMetadataPaths":paths}),
                &["DBT_CROSS_DOMAIN_DEPENDENCY_DETECTED"],
            );
        }
    }
    for n in &graph.nodes {
        let id = n.id;
        if n.coverage()
            && let Some(level) = n.criticality.value()
        {
            let criticality = level.to_lowercase();
            let critical = |rule: &str| {
                config(profile, rule)["options"]
                    .get("criticalityLevels")
                    .map_or_else(
                        || matches!(criticality.as_str(), "critical" | "high"),
                        |v| strings(v).iter().any(|s| s.to_lowercase() == criticality),
                    )
            };
            if critical(OWNER) && n.owner.value().is_none() {
                let codes = codes_by_node.get(id).map(Vec::as_slice).unwrap_or_default();
                emit(
                    OWNER,
                    id,
                    "ownership",
                    format!("Critical dbt model {id} has no valid owner metadata."),
                    "Add valid owner metadata for critical dbt models before relying on them as governed resources.",
                    reference(id, None, false),
                    json!({"criticality":criticality,"ownerResolution":n.owner.status(),"supportingDiagnosticCodes":codes}),
                    &["DBT_OWNER_MISSING"],
                );
            }
            if critical(TESTS) && !n.tests.yes() {
                emit(
                    TESTS,
                    id,
                    "metadata",
                    format!("Critical dbt model {id} does not have tests."),
                    "Add dbt tests to critical models so governance can treat them as dependable assets.",
                    reference(id, None, false),
                    json!({"criticality":criticality,"testsResolution":n.tests.status()}),
                    &[
                        "DBT_TESTS_MISSING",
                        "DBT_CRITICAL_MODEL_WITHOUT_TESTS_CANDIDATE",
                    ],
                );
            }
        }
        if n.public && matches!(n.kind, "" | "model") && !n.docs.yes() {
            emit(
                DOCS,
                id,
                "documentation",
                format!("Public or governed dbt model {id} does not have a description."),
                "Add a description so public or governed dbt models remain interpretable to downstream consumers.",
                reference(id, None, false),
                json!({"publicInterface":true,"documentationResolution":n.docs.status()}),
                &[
                    "DBT_DESCRIPTION_MISSING",
                    "DBT_PUBLIC_MODEL_UNDOCUMENTED_CANDIDATE",
                ],
            );
        }
        if n.public && n.contract_target() && !n.contract.yes() {
            emit(
                CONTRACT,
                id,
                "metadata",
                format!("Public or governed dbt model {id} does not expose contract metadata."),
                "Enable or preserve contract metadata for public or governed dbt models so downstream usage remains explicit.",
                reference(id, None, false),
                json!({"publicInterface":true,"contractResolution":n.contract.status()}),
                &["DBT_CONTRACT_MISSING_FOR_PUBLIC_MODEL_CANDIDATE"],
            );
        }
    }
    out.sort_by(|a, b| {
        (text(&a["ruleId"]), text(&a["id"])).cmp(&(text(&b["ruleId"]), text(&b["id"])))
    });
    out
}
