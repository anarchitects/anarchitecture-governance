use super::*;

pub(super) fn build(graph: &Graph) -> Vec<Value> {
    let mut out = vec![];
    let profile = graph.profile;
    let name = text(&profile["name"]);
    for n in &graph.nodes {
        let mut emit = |code: &str,
                        field: &str,
                        kind: &str,
                        message: &str,
                        recommendation: &str,
                        mut details: Value| {
            let id = n.id;
            details["governanceNodeId"] = json!(id);
            if !n.unique.is_empty() {
                details["dbtUniqueId"] = json!(n.unique);
            }
            details["field"] = json!(field);
            out.push(json!({
                "id":format!("{code}:{id}:{field}"),"code":code,
                "message":message,"severity":"warning","kind":kind,"category":"configuration",
                "source":"governance.dbt_extension","reference":reference(id,None,false),
                "recommendation":recommendation,"details":details,
                "metadata":{"technology":"dbt","boundary":"extension","field":field}
            }));
        };
        let mut missing = vec![];
        let mut skipped = vec![];
        for (field, fact, code, rule, message, hint) in [
            (
                "layer",
                &n.layer,
                "DBT_LAYER_UNRESOLVED",
                "layer-boundary",
                "Layer metadata could not be resolved from normalized dbt governance input.",
                "Populate node.classification.layer, metadata.dbt.resource.meta.layer, or a supported layer tag/path convention.",
            ),
            (
                "domain",
                &n.domain,
                "DBT_DOMAIN_UNRESOLVED",
                "domain-boundary",
                "Domain metadata could not be resolved from normalized dbt governance input.",
                "Populate node.classification.domain or metadata.dbt.resource.meta.domain, or provide a runtime-configured domain resolver convention.",
            ),
            (
                "owner",
                &n.owner,
                "DBT_OWNER_MISSING",
                "ownership-presence",
                "Owner metadata is missing, so dbt governance interpretation remains incomplete.",
                "Populate node.ownership.team, metadata.dbt.resource.owner, metadata.dbt.resource.group, or metadata.dbt.resource.meta.owner.",
            ),
        ] {
            if fact.status() == "unresolved" && (field != "owner" || n.coverage()) {
                emit(
                    code,
                    field,
                    "observation",
                    message,
                    hint,
                    json!({"resolution":"unresolved","metadataPaths":[]}),
                );
                if field != "owner" || profile["ownership"]["required"] == true {
                    missing.push(field);
                    skipped.push(rule);
                }
            }
        }
        for (field, fact, code, message, hint) in [
            (
                "owner",
                &n.owner,
                "DBT_OWNER_INVALID",
                "Owner metadata was present but not in a supported string form.",
                "Normalize owner metadata to a non-empty string value before running governance interpretation.",
            ),
            (
                "criticality",
                &n.criticality,
                "DBT_CRITICALITY_INVALID",
                "Criticality metadata was present but not in a supported string form.",
                "Normalize metadata.dbt.resource.meta.criticality to a non-empty string value.",
            ),
            (
                "publicInterface",
                &n.marker,
                "DBT_PUBLIC_MARKER_INVALID",
                "Public/governed marker metadata was present but not in a supported boolean form.",
                "Normalize metadata.dbt.resource.meta.public or metadata.dbt.resource.meta.governed to a boolean value, or use supported public/governed tags.",
            ),
        ] {
            if fact.status() == "invalid" && (field != "owner" || n.coverage()) {
                emit(
                    code,
                    field,
                    "warning",
                    message,
                    hint,
                    json!({"resolution":"invalid","invalidMetadataPaths":fact.invalid,"rawValues":fact.raw}),
                );
            }
        }
        for (field, fact) in [("layer", &n.layer), ("domain", &n.domain)] {
            if fact.status() == "ambiguous" {
                let mut details = json!({"resolution":"ambiguous","metadataPaths":fact.paths,"values":fact.values,"rawValues":fact.raw,"profileName":name});
                if !fact.invalid.is_empty() {
                    details["invalidMetadataPaths"] = json!(fact.invalid);
                }
                emit(
                    "DBT_GOVERNANCE_PROFILE_INVALID",
                    field,
                    "warning",
                    &format!(
                        "Ambiguous {field} interpretation prevents deterministic dbt governance analysis for profile \"{name}\"."
                    ),
                    "Provide one authoritative metadata source for this field or disable the conflicting resolver convention in the runtime.",
                    details,
                );
            }
        }
        if let Some(layer) = n.layer.value()
            && !list(&profile["layers"]).is_empty()
            && !graph.layers.contains(&layer)
        {
            emit(
                "DBT_GOVERNANCE_PROFILE_INVALID",
                "layer",
                "warning",
                &format!(
                    "Resolved dbt layer \"{layer}\" is not supported by governance profile \"{name}\"."
                ),
                "Align the normalized dbt layer metadata with one of the profile layers or update the runtime profile configuration.",
                json!({"resolution":"resolved","metadataPaths":n.layer.paths,"value":layer,"profileName":name,"profileLayers":graph.layers}),
            );
        }
        if !missing.is_empty() {
            emit(
                "DBT_RULE_SKIPPED_MISSING_METADATA",
                "governance-analysis",
                "observation",
                "Metadata-dependent governance analysis is partial because required dbt governance metadata is missing.",
                "Populate the missing node metadata fields so downstream governance checks can run deterministically.",
                json!({"missingMetadata":missing,"skippedRuleIds":skipped,"profileName":name}),
            );
        }
    }
    out
}
