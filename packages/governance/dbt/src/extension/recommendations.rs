use super::*;
use anarchitects_governance_core::signals::merged_signal_indices;
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Advice {
    Owner,
    Description,
    Tests,
    Contract,
    Cross,
    Hotspot,
    Layer,
}
use Advice::*;

impl Advice {
    fn labels(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Owner => ("ADD_OWNER", "Add dbt owner metadata", "ownership"),
            Description => (
                "ADD_DESCRIPTION",
                "Add dbt model description",
                "documentation",
            ),
            Tests => ("ADD_TESTS", "Add dbt tests", "documentation"),
            Contract => ("ENABLE_CONTRACT", "Enable dbt contract", "documentation"),
            Cross => (
                "REVIEW_CROSS_DOMAIN_DEPENDENCY",
                "Review cross-domain dbt dependency",
                "dependency",
            ),
            Hotspot => ("REDUCE_HIGH_FAN_IN", "Reduce dbt fan-in", "dependency"),
            Layer => (
                "FIX_LAYER_DEPENDENCY",
                "Fix dbt layer dependency",
                "boundary",
            ),
        }
    }
}
#[derive(Default)]
struct Evidence<'a> {
    diagnostic: Option<&'a Value>,
    signals: Vec<&'a Value>,
    violation: Option<&'a Value>,
    metric: Option<&'a Value>,
}

impl Evidence<'_> {
    // Keep the first trigger's wording even when later evidence raises priority.
    fn wording(&self, advice: Advice) -> (&'static str, &'static str) {
        let first = self.signals.first().map(|s| text(&s["metadata"]["code"]));
        if first.is_none() && self.diagnostic.is_none() && self.violation.is_some() {
            return match advice {
                Owner => (
                    "A critical dbt model is missing owner metadata required by the active governance rules.",
                    "Add explicit owner metadata so the critical model has a clear accountable team.",
                ),
                Description => (
                    "A public/governed dbt model is missing description metadata required by the active governance rules.",
                    "Add dbt description/docs metadata for the public/governed model.",
                ),
                Tests => (
                    "A critical dbt model is missing tests required by the active governance rules.",
                    "Add appropriate dbt tests for the critical model before treating it as governed output.",
                ),
                Contract => (
                    "A public/governed dbt model is missing contract enforcement required by the active governance rules.",
                    "Enable and define the dbt contract for this public/governed model.",
                ),
                Cross => (
                    "A cross-domain dbt dependency violates the active approval policy.",
                    "Review, approve, or redesign the cross-domain dependency so it matches the configured domain policy.",
                ),
                Layer => (
                    "This dbt dependency violates the configured layer policy.",
                    "Refactor the dependency so the source model depends only on allowed upstream layers, or update the rule config when intentional.",
                ),
                Hotspot => unreachable!("no hotspot rule"),
            };
        }
        match advice {
            Owner => (
                "Owner metadata is missing, which weakens dbt accountability and governance interpretation.",
                "Add owner metadata using node.ownership.team, metadata.dbt.resource.owner, metadata.dbt.resource.group, or metadata.dbt.resource.meta.owner.",
            ),
            Description => (
                if first == Some("DBT_PUBLIC_MODEL_UNDOCUMENTED_CANDIDATE") {
                    "A public/governed dbt model is undocumented."
                } else {
                    "This dbt model is missing descriptive documentation."
                },
                "Add a dbt description so downstream consumers understand the model purpose and usage.",
            ),
            Tests => (
                if first == Some("DBT_CRITICAL_MODEL_WITHOUT_TESTS_CANDIDATE") {
                    "A critical dbt model does not have tests."
                } else {
                    "This dbt model does not currently expose tests."
                },
                "Add relevant dbt tests for the model so governance checks can rely on validated behavior.",
            ),
            Contract => (
                "A public/governed dbt model is missing an enforced contract.",
                "Enable and define a dbt contract for the public/governed model so downstream interfaces stay explicit.",
            ),
            Cross => (
                "This dbt dependency crosses domain boundaries and should be reviewed for approval or redesign.",
                "Review whether the cross-domain dependency is intentional, approved, and still aligned with the domain policy.",
            ),
            Hotspot => (
                match first {
                    Some("DBT_ARCHITECTURAL_HOTSPOT_CANDIDATE") => {
                        "This dbt model is an architectural hotspot with concentrated dependency pressure."
                    }
                    Some(_) => "This dbt model has high fan-in and may be too central.",
                    None => {
                        "The dbt hotspot metric indicates concentrated dependency pressure around this model."
                    }
                },
                "Consider splitting responsibilities, introducing intermediate models, or reducing coupling around this model.",
            ),
            Layer => (
                "This dbt dependency appears to bypass the expected layer progression.",
                "Align the dependency with the configured layer policy or refactor through the expected intermediate layer.",
            ),
        }
    }

    fn result(&self, advice: Advice, node: &Node, edge: Option<&Edge>) -> Value {
        let (code, title, category) = advice.labels();
        let (reason, description) = self.wording(advice);
        let codes = sorted(self.signals.iter().map(|s| text(&s["metadata"]["code"])));
        let high = self.violation.is_some()
            || advice == Contract
            || codes.iter().any(|c| {
                matches!(
                    *c,
                    "DBT_ARCHITECTURAL_HOTSPOT_CANDIDATE"
                        | "DBT_PUBLIC_MODEL_UNDOCUMENTED_CANDIDATE"
                        | "DBT_CRITICAL_MODEL_WITHOUT_TESTS_CANDIDATE"
                )
            });
        let mut meta = json!({"code":code,"technology":"dbt","boundary":"extension"});
        if !node.unique.is_empty() {
            meta["dbtUniqueId"] = json!(node.unique);
        }
        let id = if let Some(e) = edge {
            meta["dependencyKey"] = json!(e.key());
            let target = if e.target.id == node.id {
                ""
            } else {
                e.target.id
            };
            stable_id("recommendation", &[code, e.id, "", target, reason])
        } else {
            meta["governanceNodeId"] = json!(node.id);
            stable_id("recommendation", &[code, "", node.id, "", reason])
        };
        let mut item = json!({"id":id,"title":title,"priority":if high{"high"}else{"medium"},
            "reason":reason,"description":description,"category":category,"reference":reference(node.id,edge,true)});
        if let Some(d) = self.diagnostic {
            meta["triggerDiagnosticCodes"] = json!([d["code"]]);
            meta["triggerDiagnosticIds"] = json!([d["id"]]);
        }
        if !codes.is_empty() {
            meta["triggerSignalCodes"] = json!(codes);
            meta["triggerSignalIds"] = json!(sorted(self.signals.iter().map(|s| text(&s["id"]))));
            item["signalIds"] = meta["triggerSignalIds"].clone();
        }
        if let Some(v) = self.violation {
            meta["triggerViolationIds"] = json!([v["id"]]);
        }
        if let Some(m) = self.metric {
            meta["triggerMeasurementIds"] = json!([m["id"]]);
            item["measurementIds"] = meta["triggerMeasurementIds"].clone();
        }
        item["metadata"] = meta;
        item
    }
}

pub(super) fn build(
    graph: &Graph,
    diagnostics: &[Value],
    signals: &[Value],
    violations: &[Value],
    measurements: &[Value],
) -> Vec<Value> {
    let mut evidence: BTreeMap<(Advice, &str), Evidence> = BTreeMap::new();
    for d in diagnostics {
        if d["code"] == "DBT_OWNER_MISSING" {
            evidence
                .entry((Owner, text(&d["reference"]["nodeId"])))
                .or_default()
                .diagnostic = Some(d);
        }
    }
    for i in merged_signal_indices(signals) {
        let s = &signals[i];
        let advice = match text(&s["metadata"]["code"]) {
            "DBT_OWNER_MISSING" => Owner,
            "DBT_DESCRIPTION_MISSING" | "DBT_PUBLIC_MODEL_UNDOCUMENTED_CANDIDATE" => Description,
            "DBT_TESTS_MISSING" | "DBT_CRITICAL_MODEL_WITHOUT_TESTS_CANDIDATE" => Tests,
            "DBT_CONTRACT_MISSING_FOR_PUBLIC_MODEL_CANDIDATE" => Contract,
            "DBT_CROSS_DOMAIN_DEPENDENCY_DETECTED" => Cross,
            "DBT_LAYER_BYPASS_CANDIDATE" => Layer,
            "DBT_HIGH_FAN_IN" | "DBT_ARCHITECTURAL_HOTSPOT_CANDIDATE" => Hotspot,
            _ => continue,
        };
        let subject = text(s.get("relationId").unwrap_or(&s["nodeId"]));
        evidence
            .entry((advice, subject))
            .or_default()
            .signals
            .push(s);
    }
    for v in violations {
        let advice = match text(&v["ruleId"]) {
            "dbt/critical-models-require-owner" => Owner,
            "dbt/critical-models-require-tests" => Tests,
            "dbt/public-models-require-description" => Description,
            "dbt/public-models-require-contract" => Contract,
            "dbt/no-disallowed-layer-dependency" => Layer,
            "dbt/cross-domain-dependencies-require-approval" => Cross,
            _ => continue,
        };
        evidence
            .entry((advice, text(&v["subjectId"])))
            .or_default()
            .violation = Some(v);
    }
    if let Some(m) = measurements.iter().find(|m| m["id"] == "dbt-hotspot-count") {
        for id in strings(&m["metadata"]["countedNodeIds"]) {
            evidence.entry((Hotspot, id)).or_default().metric = Some(m);
        }
    }
    let mut out = vec![];
    for node in &graph.nodes {
        for advice in [Owner, Description, Tests, Contract, Hotspot] {
            if let Some(item) = evidence.get(&(advice, node.id)) {
                out.push(item.result(advice, node, None));
            }
        }
    }
    for edge in graph.edges() {
        for advice in [Layer, Cross] {
            if let Some(item) = evidence.get(&(advice, edge.id)) {
                out.push(item.result(advice, edge.source, Some(&edge)));
            }
        }
    }
    out.sort_by(|a, b| text(&a["id"]).cmp(text(&b["id"])));
    out
}
