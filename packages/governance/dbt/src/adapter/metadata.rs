//! Project the manifest's resource, table and source metadata without interpreting it.
use super::{extensions, strings, text};
use serde_json::{Value, json};
use std::path::Path;

pub(super) fn copy_text(to: &mut Value, from: &Value, fields: &[(&str, &str)]) {
    for &(key, name) in fields {
        if let Some(s) = text(&from[key]) {
            to[name] = json!(s);
        }
    }
}

fn owner(value: &Value) -> Option<Value> {
    if let Some(name) = text(value) {
        return Some(json!(name));
    }
    let mut fields = json!({});
    copy_text(
        &mut fields,
        value,
        &[("name", "name"), ("team", "team"), ("email", "email")],
    );
    (!fields.as_object()?.is_empty()).then_some(fields)
}

fn ownership(r: &Value, resolved: &Value) -> Option<Value> {
    let value = owner(&r["owner"])
        .or_else(|| text(&r["group"]).map(Value::from))
        .or_else(|| owner(&resolved["owner"]))?;
    let mut result = json!({"source":"dbt-manifest"});
    if let Some(team) = text(&value)
        .or_else(|| text(&value["name"]))
        .or_else(|| text(&value["team"]))
    {
        result["team"] = json!(team);
    }
    if let Some(email) = text(&value["email"]) {
        result["contacts"] = json!([email]);
    }
    Some(result)
}

// Precedence is per field. A partial override must not discard inherited facts.
// Only the companion namespace defines the two approval flags.
fn governance(r: &Value) -> Value {
    let mut resolved = json!({});
    for (prefix, meta) in [
        ("config.meta", &r["config"]["meta"]),
        ("table.meta", &r["meta"]),
        ("source.meta", &r["source_meta"]),
    ] {
        if !meta.is_object() || (prefix == "source.meta" && r["resource_type"] != "source") {
            continue;
        }
        for (suffix, values) in [
            (
                ".anarchitects.governance",
                &meta["anarchitects"]["governance"],
            ),
            (".governance", &meta["governance"]),
            ("", meta),
        ] {
            for key in [
                "owner",
                "domain",
                "layer",
                "criticality",
                "publicInterface",
                "crossDomainApproved",
            ] {
                if resolved.get(key).is_some() {
                    continue;
                }
                let v = &values[key];
                let candidate = match key {
                    "owner" => owner(v),
                    "publicInterface" | "crossDomainApproved"
                        if suffix == ".anarchitects.governance" =>
                    {
                        v.as_bool().map(Value::from)
                    }
                    "publicInterface" | "crossDomainApproved" => None,
                    _ => text(v).map(Value::from),
                };
                if let Some(value) = candidate {
                    resolved[key] = value;
                    resolved["provenance"][key] = json!(format!("{prefix}{suffix}"));
                }
            }
        }
    }
    resolved
}

fn classification(meta: &Value, resolved: &Value, tags: &[&str]) -> Value {
    let mut result = json!({});
    copy_text(
        &mut result,
        resolved,
        &[("domain", "domain"), ("layer", "layer")],
    );
    if let Some(scope) = text(&meta["governance"]["scope"])
        .or_else(|| text(&meta["scope"]))
        .or_else(|| {
            tags.iter()
                .find_map(|s| s.strip_prefix("scope:").filter(|s| !s.is_empty()))
        })
    {
        result["scope"] = json!(scope);
    }
    if !tags.is_empty() {
        result["tags"] = json!(tags);
    }
    result
}

fn endpoint(r: &Value) -> Value {
    let mut identity = json!({});
    copy_text(
        &mut identity,
        r,
        &[
            ("unique_id", "uniqueId"),
            ("resource_type", "resourceType"),
            ("package_name", "packageName"),
            ("name", "resourceName"),
            ("source_name", "sourceName"),
        ],
    );
    let fqn = strings(&r["fqn"]);
    if !fqn.is_empty() {
        identity["fqn"] = json!(fqn);
    }
    let mut relation = json!({});
    copy_text(
        &mut relation,
        r,
        &[
            ("database", "database"),
            ("schema", "schema"),
            ("alias", "alias"),
            ("relation_name", "relationName"),
        ],
    );
    json!({"identity":identity,"relation":relation})
}

pub(super) fn lineage(source: &Value, target: &Value) -> Value {
    let from = endpoint(source);
    let to = endpoint(target);
    let mut dep = json!({});
    copy_text(
        &mut dep,
        target,
        &[("package_name", "packageName"), ("name", "name")],
    );
    let kind = if target["resource_type"] == "source" {
        copy_text(&mut dep, target, &[("source_name", "sourceName")]);
        "source"
    } else {
        if let Some(fqn) = to["identity"].get("fqn") {
            dep["fqn"] = fqn.clone();
        }
        "ref"
    };
    extensions(
        json!({"kind":"relation","technology":"dbt","relationKind":"lineage",
        "source":from,"target":to,"lineage":{"relationKind":"lineage","dependencyKind":kind,
            "artifactDependencyKind":"depends_on.nodes",(kind):dep}}),
    )
}

pub(super) fn source_path(root: &Path, r: &Value) -> Option<std::path::PathBuf> {
    text(&r["original_file_path"]).map(|path| super::artifacts::resolve(root, path))
}

pub(super) fn node(root: &Path, r: &Value, semantic: bool) -> (Value, Vec<&'static str>) {
    let kind = &r["resource_type"];
    let path = source_path(root, r);
    let tags = strings(&r["tags"]);
    let resolved = governance(r);
    let mut data = endpoint(r);
    data["kind"] = json!("node");
    data["technology"] = json!("dbt");
    data["nodeKind"] = json!("resource");
    data["resourceType"] = kind.clone();
    if let Some(fqn) = data["identity"].get("fqn") {
        data["identity"]["fullyQualifiedName"] = json!(strings(fqn).join("."));
    }
    copy_text(
        &mut data["relation"],
        r,
        &[("path", "path"), ("original_file_path", "originalFilePath")],
    );
    if let Some(path) = &path {
        data["relation"]["sourcePath"] = json!(path);
    }

    data["resource"] = resource_metadata(r, &tags, &resolved);
    let mut validation = json!({});
    if !r["tests"].is_null() {
        validation["tests"] = r["tests"].clone();
    }
    let contract = if r["config"]["contract"].is_null() {
        &r["contract"]
    } else {
        &r["config"]["contract"]
    };
    if !contract.is_null() {
        validation["contract"] = contract.clone();
    }
    data["validation"] = validation;
    data["documentation"] = documentation(r);
    let documented =
        data["documentation"]["hasDescription"] == true || data["documentation"]["hasDocs"] == true;
    let mut missing = Vec::new();
    if !semantic {
        if data["relation"]["relationName"].is_null() {
            missing.push("relation.relationName");
        }
        if r["tests"].is_null() {
            missing.push("validation.tests");
        }
        if kind != "source" && contract.is_null() {
            missing.push("validation.contract");
        }
    }
    if !documented {
        missing.push("documentation.description");
    }

    let asset = if semantic { "semantic" } else { "data" };
    let mut node = json!({
        "id": r["unique_id"], "name": r["name"], "kind": "resource",
        "technology": "dbt", "sourceSystem": "dbt", "tags": tags,
        "root": path.as_deref().and_then(Path::parent).unwrap_or(root),
        "metadata": {"governance": {"kind":"asset", "assetKind":asset}}
    });
    node["extensions"] = extensions(data);
    if let Some(path) = path {
        node["path"] = json!(path);
    }
    let class = classification(&r["meta"], &resolved, &tags);
    if class != json!({}) {
        node["classification"] = class;
    }
    if let Some(owner) = ownership(r, &resolved) {
        node["ownership"] = owner;
    }
    if documented {
        node["metadata"]["documentation"] = json!(true);
    }
    (node, missing)
}

fn resource_metadata(r: &Value, tags: &[&str], resolved: &Value) -> Value {
    let mut resource = json!({"tags":tags,"meta":{}});
    if r["meta"].is_object() {
        resource["meta"] = r["meta"].clone();
    }
    if r["resource_type"] == "source" && r["source_meta"].is_object() {
        resource["sourceMeta"] = r["source_meta"].clone();
    }
    if resolved.get("provenance").is_some() {
        resource["resolvedGovernanceMeta"] = resolved.clone();
    }
    if let Some(m) = text(&r["config"]["materialized"]).or_else(|| text(&r["materialized"])) {
        resource["materialization"] = json!(m);
    }
    if !r["owner"].is_null() {
        resource["owner"] = r["owner"].clone();
    }
    copy_text(&mut resource, r, &[("group", "group"), ("type", "subtype")]);
    resource
}

fn documentation(r: &Value) -> Value {
    let docs = &r["docs"];
    let description = text(&r["description"]);
    let mut documentation =
        json!({"hasDescription":description.is_some(),"hasDocs":docs.is_object()});
    if let Some(desc) = description {
        documentation["description"] = json!(desc);
    }
    if docs.is_object() {
        documentation["docs"] = docs.clone();
        if docs["show"].is_boolean() {
            documentation["docsShow"] = docs["show"].clone();
        }
    }
    documentation
}

pub(super) fn evidence(root: &Path, r: &Value, dependencies: &[&str]) -> Value {
    let mut entry = json!({"uniqueId":r["unique_id"],"resourceType":r["resource_type"],
        "name":r["name"],"packageName":r["package_name"],"dependsOnNodeIds":dependencies});
    if let Some(path) = source_path(root, r) {
        entry["originalFilePath"] = r["original_file_path"].clone();
        entry["sourcePath"] = json!(path);
    }
    if r["meta"].is_object() {
        entry["meta"] = r["meta"].clone();
    }
    if r["resource_type"] == "test" {
        entry["targetNodeIds"] = json!(dependencies);
        if let Some(kind) = text(&r["test_metadata"]["name"]).or_else(|| text(&r["type"])) {
            entry["testType"] = json!(kind);
        }
        let mut tags = strings(&r["tags"]);
        tags.sort_unstable();
        if !tags.is_empty() {
            entry["tags"] = json!(tags);
        }
    } else {
        if r["resource_type"] == "exposure" {
            entry["role"] = json!("consumer-context");
        } else {
            entry["role"] = json!("semantic-asset");
            entry["canonicalNodeId"] = r["unique_id"].clone();
        }
        let fqn = strings(&r["fqn"]);
        if !fqn.is_empty() {
            entry["fullyQualifiedName"] = json!(fqn.join("."));
            entry["fqn"] = json!(fqn);
        }
        copy_text(
            &mut entry,
            r,
            &[
                ("type", "subtype"),
                ("group", "group"),
                ("description", "description"),
            ],
        );
        if !r["owner"].is_null() {
            entry["owner"] = r["owner"].clone();
        }
        for key in ["config", "docs"] {
            if r[key].is_object() {
                entry[key] = r[key].clone();
            }
        }
        entry["payload"] = r.clone();
    }
    entry
}
