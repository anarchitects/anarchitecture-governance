use super::{artifacts::Artifacts, diagnostic, extensions, metadata, text};
use icu_collator::Collator;
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::Path};

const COLLECTIONS: [&str; 7] = [
    "nodes",
    "sources",
    "exposures",
    "metrics",
    "semantic_models",
    "unit_tests",
    "saved_queries",
];
type Resources<'a> = BTreeMap<&'a str, &'a Value>;

fn provenance(item: &mut Value) {
    item["source"] = json!({"id":"dbt-manifest","name":"dbt manifest","type":"artifact"});
    item["authority"] = json!("discovered");
    item["confidence"] = json!(1);
}

fn data_asset(r: &Value) -> bool {
    matches!(
        text(&r["resource_type"]),
        Some("model" | "source" | "seed" | "snapshot")
    )
}

fn dependencies(r: &Value) -> Result<Vec<&str>, &'static str> {
    let Some(dep) = r.get("depends_on") else {
        return Ok(vec![]);
    };
    if !dep.is_object() {
        return Err("depends_on");
    }
    let Some(nodes) = dep.get("nodes") else {
        return Ok(vec![]);
    };
    let field = "depends_on.nodes";
    let mut ids = nodes
        .as_array()
        .ok_or(field)?
        .iter()
        .map(|v| text(v).map(str::trim).ok_or(field))
        .collect::<Result<Vec<_>, _>>()?;
    ids.sort_unstable();
    Ok(ids)
}

fn resource_problem(r: &Value, root: &Path, field: Option<&str>) -> Value {
    let kind = text(&r["resource_type"]).unwrap_or("unknown");
    let mut details = json!({"resourceType":kind});
    let mut d = if let Some(field) = field {
        details["field"] = json!(field);
        let mut d = diagnostic(
            "missing_resource_identity",
            format!("dbt resource type \"{kind}\" is missing required identity field \"{field}\"."),
            "Regenerate the manifest or fix the underlying dbt resource so identity fields are present.",
        );
        if let Some(path) = metadata::source_path(root, r) {
            d["path"] = json!(path);
        }
        d
    } else if r.is_object() {
        diagnostic(
            "skipped_resource_type",
            format!("Skipped unsupported dbt resource type \"{kind}\"."),
            "Add adapter support for this resource type if downstream governance needs it.",
        )
    } else {
        diagnostic(
            "unsupported_resource_shape",
            "dbt manifest resource must be an object.",
            "Ensure the manifest resource entry is an object with the expected dbt fields.",
        )
    };
    if let Some(id) = text(&r["unique_id"]) {
        d["dbtUniqueId"] = json!(id);
        details["uniqueId"] = json!(id);
    }
    d["details"] = details;
    d
}

fn incomplete(node: &Value, missing: Vec<&str>) -> Value {
    let id = &node["id"];
    let mut d = diagnostic(
        "incomplete_metadata",
        "Normalized dbt node is missing optional metadata that downstream extensions may use for dbt-aware analysis.",
        "Provide manifest artifacts with richer dbt metadata if downstream extensions need these facts.",
    );
    d["dbtUniqueId"] = id.clone();
    d["reference"] = json!({"nodeId":id});
    d["details"] = json!({"uniqueId":id,"missingFields":missing});
    if let Some(path) = node.get("path") {
        d["path"] = path.clone();
    }
    d
}

fn target_issue(source: &str, target: &str, absent: bool) -> Value {
    let mut d = if absent {
        diagnostic(
            "unresolved_dependency_target",
            format!(
                "dbt relation target node \"{target}\" could not be resolved from manifest artifacts."
            ),
            "Ensure the manifest includes the referenced upstream node or use matching artifact versions.",
        )
    } else {
        diagnostic(
            "dependency_target_not_normalized",
            format!(
                "dbt relation target node \"{target}\" was present in manifest artifacts but was not normalized as a governance node."
            ),
            "Review the target resource diagnostics to determine why the dependency target could not be normalized.",
        )
    };
    d["dbtUniqueId"] = json!(source);
    d["reference"] = json!({"nodeId":source,"relatedNodeIds":[source,target]});
    d["details"] = json!({"sourceUniqueId":source,"targetUniqueId":target});
    d
}

// Only data assets contribute lineage. Semantic dependencies and tests are
// evidence on the workspace and must not inflate the canonical edge count.
fn relations(all: &Resources, assets: &Resources, diagnostics: &mut Vec<Value>) -> Vec<Value> {
    let (mut absent, mut invalid, mut unsupported) = (0, 0, 0);
    let mut edges = Vec::new();
    for (&source, &resource) in assets {
        let mut targets = match dependencies(resource) {
            Ok(ids) => ids,
            Err(field) => {
                let mut d = diagnostic(
                    "unsupported_dependency_shape",
                    format!(
                        "dbt relation metadata for node \"{source}\" has unsupported shape at \"{field}\"."
                    ),
                    "Provide manifest dependency metadata with depends_on.nodes as an array of dbt unique IDs.",
                );
                d["dbtUniqueId"] = json!(source);
                d["reference"] = json!({"nodeId":source});
                d["details"] = json!({"sourceUniqueId":source,"field":field});
                diagnostics.push(d);
                unsupported += 1;
                continue;
            }
        };
        targets.dedup();
        for target in targets {
            let Some(record) = all.get(target) else {
                diagnostics.push(target_issue(source, target, true));
                absent += 1;
                continue;
            };
            if !data_asset(record) {
                continue;
            }
            let Some(upstream) = assets.get(target) else {
                diagnostics.push(target_issue(source, target, false));
                invalid += 1;
                continue;
            };
            let mut relation = json!({"id":format!("dbt:lineage:{source}->{target}"),"sourceNodeId":source,
                "targetNodeId":target,"kind":"dependency","extensions":metadata::lineage(resource,upstream),"metadata":{}});
            provenance(&mut relation);
            edges.push(relation);
        }
    }
    if absent + invalid + unsupported > 0 {
        let mut d = diagnostic(
            "partial_dependency_mapping",
            "dbt relation mapping completed with unresolved or unsupported relation metadata.",
            "Review relation diagnostics to understand which manifest edges could not be mapped.",
        );
        d["details"] = json!({
            "mappedCount": edges.len(), "unresolvedCount": absent,
            "notNormalizedCount": invalid, "unsupportedCount": unsupported
        });
        diagnostics.push(d);
    }
    edges
}

fn workspace_data(a: &Artifacts, ids: Vec<&str>, tests: Vec<Value>, semantic: Vec<Value>) -> Value {
    let mut manifest = json!({});
    metadata::copy_text(
        &mut manifest,
        &a.manifest["metadata"],
        &[
            ("project_name", "projectName"),
            ("dbt_schema_version", "dbtSchemaVersion"),
            ("dbt_version", "dbtVersion"),
            ("adapter_type", "adapterType"),
            ("generated_at", "generatedAt"),
            ("invocation_id", "invocationId"),
        ],
    );
    let mut data = json!({"kind":"workspace","technology":"dbt","projectName":a.project["name"],
        "project":a.project,"artifactPaths":a.paths,"manifest":manifest,"projectNodeIds":ids});
    for (field, key) in [
        ("version", "projectVersion"),
        ("profile", "profile"),
        ("configVersion", "configVersion"),
    ] {
        if let Some(value) = a.project.get(field) {
            data[key] = value.clone();
        }
    }
    if !tests.is_empty() {
        data["testEvidence"] = Value::Array(tests);
    }
    if !semantic.is_empty() {
        data["semanticResources"] = Value::Array(semantic);
    }
    data
}

pub(super) fn workspace(a: &Artifacts) -> Value {
    let root = Path::new(a.paths["projectDir"].as_str().unwrap());
    let mut all = Resources::new();
    for collection in COLLECTIONS {
        if let Some(rows) = a.manifest[collection].as_object() {
            all.extend(rows.iter().map(|(key, value)| (key.as_str(), value)));
        }
    }
    // Match the published adapter's localeCompare ordering for records. ID lists
    // inside an expansion use plain string ordering, independent of collation.
    let collator =
        Collator::try_new(Default::default(), Default::default()).expect("compiled root collation");
    let mut resources: Vec<_> = all.iter().collect();
    resources.sort_by(|(a, _), (b, _)| collator.compare(a, b));
    let mut nodes = BTreeMap::new();
    let mut assets = Resources::new();
    let mut tests = Vec::new();
    let mut semantic = Vec::new();
    let mut diagnostics = Vec::new();
    let (mut skipped, mut invalid) = (0, 0);
    for (_, &r) in resources {
        let kind = text(&r["resource_type"]).unwrap_or("unknown");
        let context = matches!(kind, "test" | "exposure");
        let is_semantic = matches!(kind, "metric" | "semantic_model" | "saved_query");
        if !context && !is_semantic && !data_asset(r) {
            diagnostics.push(resource_problem(r, root, None));
            skipped += 1;
            continue;
        }
        if let Some(field) = ["unique_id", "package_name", "name"]
            .into_iter()
            .find(|&key| text(&r[key]).is_none())
        {
            if !context {
                diagnostics.push(resource_problem(r, root, Some(field)));
                invalid += 1;
            }
            continue;
        }
        if context || is_semantic {
            let evidence = metadata::evidence(root, r, &dependencies(r).unwrap_or_default());
            if kind == "test" {
                tests.push(evidence);
            } else {
                semantic.push(evidence);
            }
            if context {
                continue;
            }
        }
        let id = r["unique_id"].as_str().unwrap();
        let (mut node, missing) = metadata::node(root, r, is_semantic);
        provenance(&mut node);
        if !missing.is_empty() {
            diagnostics.push(incomplete(&node, missing));
        }
        if !is_semantic {
            assets.insert(id, r);
        }
        nodes.insert(id, node);
    }
    if skipped + invalid > 0 {
        let mut d = diagnostic(
            "partial_normalization",
            "dbt manifest normalization completed with skipped or invalid resources.",
            "Review skipped or invalid node diagnostics to understand incomplete adapter coverage.",
        );
        d["details"] =
            json!({"normalizedCount":nodes.len(),"skippedCount":skipped,"invalidCount":invalid});
        diagnostics.push(d);
    }
    let mut edges = relations(&all, &assets, &mut diagnostics);
    let ids = nodes.keys().copied().collect();
    let mut nodes: Vec<_> = nodes.into_values().collect();
    for (records, field) in [
        (&mut tests, "uniqueId"),
        (&mut semantic, "uniqueId"),
        (&mut nodes, "id"),
        (&mut edges, "id"),
    ] {
        records.sort_by(|a, b| {
            collator.compare(a[field].as_str().unwrap(), b[field].as_str().unwrap())
        });
    }
    let name = a.project["name"].as_str().unwrap();
    let mut result = json!({"workspaceId":format!("dbt:{name}"),"workspaceName":name,
        "workspaceRoot":root,"metadata":{"adapter":"dbt","paths":a.paths}});
    result["nodes"] = Value::Array(nodes);
    result["relations"] = Value::Array(edges);
    result["diagnostics"] = Value::Array(diagnostics);
    result["extensions"] = extensions(workspace_data(a, ids, tests, semantic));
    result
}
