use super::*;

// These scores belong to the dbt measurements. Weighting and health remain in Core.
fn count(
    slug: &str,
    label: &str,
    family: &str,
    field: &str,
    ids: Vec<&str>,
    mut evidence: Value,
) -> Value {
    let id = format!("dbt-{slug}-count");
    let total = ids.len();
    let informational = matches!(slug, "model" | "dependency");
    let mut score = 100usize;
    if !informational && total > 0 {
        score = score.saturating_sub(total * 25);
        evidence["penaltyPerOccurrence"] = json!(25);
    }
    evidence["metricId"] = json!(id);
    evidence["rawKind"] = json!("count");
    evidence["healthSemantics"] = json!(if informational {
        "informational-count"
    } else {
        "defect-count"
    });
    evidence["count"] = json!(total);
    evidence[field] = json!(ids);
    let mut metric = json!({"id":id,"name":format!("dbt {label} Count"),"family":family,"value":total,
        "score":score,"unit":"count","maxScore":100,"metadata":evidence,"sourcePluginId":EXTENSION_ID});
    if !list(&evidence["countedSignalIds"]).is_empty() {
        metric["signalIds"] = evidence["countedSignalIds"].clone();
    }
    metric
}

fn ratio(slug: &str, label: &str, eligible: &[&str], counted: Vec<&str>) -> Value {
    let id = format!("dbt-{slug}-ratio");
    let denominator = eligible.len();
    let numerator = counted.len();
    let raw = if denominator == 0 {
        0.0
    } else {
        numerator as f64 / denominator as f64
    };
    // Match the reference toFixed(4) before scaling the coverage score.
    // Preserve which side of a half step the original binary fraction lies on.
    let scaled = raw * 10_000.0;
    let rounded = if scaled.fract() == 0.5 && raw.mul_add(10_000.0, -scaled) < 0.0 {
        scaled.floor()
    } else {
        scaled.round()
    };
    let ratio = rounded / 10_000.0;
    let score = if denominator == 0 {
        100.0
    } else {
        rounded / 100.0
    };
    let family = if slug == "ownership-completeness" {
        "ownership"
    } else {
        "documentation"
    };
    json!({"id":id,"name":format!("dbt {label} Ratio"),"family":family,"value":ratio,"score":score,
        "maxScore":100,"unit":"ratio","sourcePluginId":EXTENSION_ID,
        "metadata":{"metricId":id,"rawKind":"ratio","healthSemantics":"coverage-ratio",
            "numerator":numerator,"denominator":denominator,"ratio":ratio,"zeroDenominator":denominator==0,
            "eligibleNodeIds":eligible,"countedNodeIds":counted}})
}

pub(super) fn measure(
    graph: &Graph,
    diagnostics: &[Value],
    signals: &[Value],
    violations: &[Value],
) -> Vec<Value> {
    let models = sorted(graph.nodes.iter().filter(|n| n.model).map(|n| n.id));
    let model_edges = || graph.edges().filter(|e| e.source.model && e.target.model);
    let cross: Vec<_> = signals
        .iter()
        .filter(|s| s["metadata"]["code"] == "DBT_CROSS_DOMAIN_DEPENDENCY_DETECTED")
        .collect();
    let hotspots: Vec<_> = signals
        .iter()
        .filter(|s| {
            matches!(
                text(&s["metadata"]["code"]),
                "DBT_HIGH_FAN_IN" | "DBT_HIGH_FAN_OUT" | "DBT_ARCHITECTURAL_HOTSPOT_CANDIDATE"
            )
        })
        .collect();
    let cross_domain = model_edges().filter(|e| {
        matches!((e.source.domain.value(), e.target.domain.value()), (Some(a), Some(b)) if a != b)
    });
    let layer_violations = violations
        .iter()
        .filter(|v| v["ruleId"] == "dbt/no-disallowed-layer-dependency");
    let mut metrics = vec![
        count(
            "model",
            "Model",
            "architecture",
            "countedNodeIds",
            models.clone(),
            json!({}),
        ),
        count(
            "dependency",
            "Dependency",
            "architecture",
            "countedRelationIds",
            sorted(model_edges().map(|e| e.id)),
            json!({}),
        ),
        count(
            "cross-domain-dependency",
            "Cross-Domain Dependency",
            "boundaries",
            "countedRelationIds",
            sorted(cross_domain.map(|e| e.id)),
            json!({"countedSignalIds": sorted(cross.iter().map(|s| text(&s["id"])))}),
        ),
        count(
            "layer-violation",
            "Layer Violation",
            "boundaries",
            "countedViolationIds",
            sorted(layer_violations.map(|v| text(&v["id"]))),
            json!({"rulePackId": "dbt-architecture-basic"}),
        ),
    ];
    for (slug, label) in [
        ("ownership-completeness", "Ownership Completeness"),
        ("documentation-coverage", "Documentation Coverage"),
        ("test-coverage", "Test Coverage"),
        ("contract-adoption", "Contract Adoption"),
    ] {
        let included = graph.nodes.iter().filter(|n| {
            n.model
                && match slug {
                    "ownership-completeness" => n.owner.value().is_some(),
                    "documentation-coverage" => n.docs.yes(),
                    "test-coverage" => n.tests.yes(),
                    _ => n.contract.yes(),
                }
        });
        metrics.push(ratio(slug, label, &models, sorted(included.map(|n| n.id))));
    }
    metrics.push(count(
        "hotspot",
        "Hotspot",
        "architecture",
        "countedNodeIds",
        sorted(hotspots.iter().map(|s| text(&s["nodeId"]))),
        json!({"countedSignalIds":sorted(hotspots.iter().map(|s|text(&s["id"])))}),
    ));
    for (field, label, code) in [
        ("layer", "Layer", "DBT_LAYER_UNRESOLVED"),
        ("domain", "Domain", "DBT_DOMAIN_UNRESOLVED"),
    ] {
        let matching = || diagnostics.iter().filter(|d| d["code"] == code);
        let ids = sorted(matching().map(|d| text(&d["id"])));
        metrics.push(count(
            &format!("unresolved-{field}"),
            &format!("Unresolved {label}"),
            "boundaries",
            "countedNodeIds",
            sorted(matching().map(|d| text(&d["reference"]["nodeId"]))),
            json!({"countedDiagnosticIds": ids, "countedDiagnosticCodes": [code]}),
        ));
    }
    metrics
}
