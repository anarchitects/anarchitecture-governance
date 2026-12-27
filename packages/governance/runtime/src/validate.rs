//! Shared standalone document schemas. Preserve opaque evidence, rule
//! options and metadata for Core, including partially classified nodes.
use crate::list;
use serde_json::{Value, json};
use std::collections::HashSet;

struct Issues(&'static str, Vec<Value>);
fn pointer(parent: &str, key: &str) -> String {
    format!("{parent}/{}", key.replace('~', "~0").replace('/', "~1"))
}

impl Issues {
    fn add(&mut self, path: &str, code: &str, message: impl Into<String>) {
        self.1.push(json!({"path":path,"code":format!("governance.{}.{code}",self.0),"message":message.into()}));
    }
    fn bad(&mut self, path: &str, message: impl Into<String>) {
        self.add(path, "invalid_value", message)
    }
    fn wrong(&mut self, path: &str, message: impl Into<String>) {
        self.add(path, "invalid_field_type", message)
    }
    fn fields(&mut self, v: &Value, path: &str, required: &[&str], optional: &[&str]) -> bool {
        let Some(obj) = v.as_object() else {
            self.wrong(
                if path.is_empty() { "/" } else { path },
                "Expected an object.",
            );
            return false;
        };
        for key in obj.keys() {
            if !required.contains(&key.as_str()) && !optional.contains(&key.as_str()) {
                let p = pointer(path, key);
                if path.is_empty()
                    && self.0 == "workspace_schema"
                    && matches!(key.as_str(), "projects" | "dependencies")
                {
                    self.add(
                        &p,
                        "unsupported_legacy_field",
                        format!("Use nodes and relations instead of {key}."),
                    );
                } else {
                    self.add(
                        &p,
                        "unknown_field",
                        format!("Unknown field {key:?} is not allowed."),
                    );
                }
            }
        }
        for key in required {
            if !obj.contains_key(*key) {
                self.add(
                    &pointer(path, key),
                    "missing_required_field",
                    format!("{key} is required."),
                );
            }
        }
        true
    }
    fn strings(&mut self, v: &Value, path: &str, keys: &[&str], nonempty: &[&str]) {
        for key in keys {
            let Some(value) = v.get(key) else { continue };
            let p = pointer(path, key);
            match value.as_str() {
                None => self.wrong(&p, format!("{key} must be a string.")),
                Some(s) if nonempty.contains(key) && s.trim().is_empty() => {
                    self.bad(&p, format!("{key} must be non-empty."))
                }
                Some(s)
                    if matches!(*key, "root" | "path")
                        && (s.is_empty() || std::path::Path::new(s).is_absolute()) =>
                {
                    let label = if path == "/workspace" {
                        "Workspace"
                    } else {
                        "Node"
                    };
                    self.add(
                        &p,
                        "invalid_path",
                        format!("{label} {key} must be a normalized relative path."),
                    );
                }
                _ => (),
            }
        }
    }
    fn records(&mut self, v: &Value, path: &str) {
        for key in [
            "classification",
            "ownership",
            "perspective",
            "source",
            "metadata",
        ] {
            if v.get(key).is_some_and(|x| !x.is_object()) {
                self.wrong(&pointer(path, key), format!("{key} must be an object."));
            }
        }
        for key in ["capabilities", "diagnostics", "evidence"] {
            if v.get(key).is_some_and(|x| {
                x.as_array()
                    .is_none_or(|a| a.iter().any(|e| !e.is_object()))
            }) {
                self.wrong(
                    &pointer(path, key),
                    format!("{key} must be an array of objects."),
                );
            }
        }
        if v.get("confidence").is_some_and(|x| !x.is_number()) {
            self.wrong(&pointer(path, "confidence"), "confidence must be a number.");
        }
    }
    fn array<'a>(&mut self, v: &'a Value, path: &str) -> &'a [Value] {
        if !v.is_array() {
            self.wrong(path, "Expected an array.");
        }
        list(v)
    }
}

pub fn workspace(doc: &Value) -> Vec<Value> {
    let mut errors = Issues("workspace_schema", vec![]);
    if !errors.fields(
        doc,
        "",
        &["schemaVersion", "workspace", "nodes", "relations"],
        &[],
    ) {
        return errors.1;
    }
    if let Some(version) = doc.get("schemaVersion") {
        if version.as_i64().is_none() {
            errors.wrong("/schemaVersion", "schemaVersion must be an integer.");
        } else if version != 1 {
            errors.add(
                "/schemaVersion",
                "unsupported_schema_version",
                "schemaVersion must equal 1.",
            );
        }
    }
    if let Some(header) = doc.get("workspace") {
        errors.fields(
            header,
            "/workspace",
            &["name"],
            &["id", "root", "metadata", "diagnostics", "capabilities"],
        );
        errors.strings(
            header,
            "/workspace",
            &["name", "id", "root"],
            &["id", "name"],
        );
        errors.records(header, "/workspace");
    }
    let mut nodes = HashSet::new();
    let mut roots = HashSet::new();
    let mut edges = HashSet::new();
    if let Some(items) = doc.get("nodes") {
        for (i, node) in errors.array(items, "/nodes").iter().enumerate() {
            let p = format!("/nodes/{i}");
            if !errors.fields(
                node,
                &p,
                &["id"],
                &[
                    "name",
                    "kind",
                    "technology",
                    "sourceSystem",
                    "root",
                    "path",
                    "tags",
                    "classification",
                    "ownership",
                    "perspective",
                    "source",
                    "evidence",
                    "authority",
                    "confidence",
                    "metadata",
                ],
            ) {
                continue;
            }
            errors.strings(
                node,
                &p,
                &[
                    "id",
                    "name",
                    "kind",
                    "technology",
                    "sourceSystem",
                    "path",
                    "root",
                    "authority",
                ],
                &["id"],
            );
            errors.records(node, &p);
            if let Some(tags) = node.get("tags") {
                let mut seen = HashSet::new();
                for (j, tag) in errors.array(tags, &format!("{p}/tags")).iter().enumerate() {
                    let path = format!("{p}/tags/{j}");
                    match tag.as_str() {
                        None => errors.wrong(&path, "Each tag must be a string."),
                        Some(s) if s.is_empty() || s != s.trim() || !seen.insert(s) => {
                            errors.bad(&path, "Tags must be unique, non-empty and trimmed.")
                        }
                        _ => (),
                    }
                }
            }
            for (key, seen) in [("id", &mut nodes), ("root", &mut roots)] {
                if let Some(s) = node[key].as_str()
                    && !seen.insert(s)
                {
                    errors.add(
                        &pointer(&p, key),
                        &format!("duplicate_node_{key}"),
                        format!("Duplicate node {key} {s:?} is not allowed."),
                    );
                }
            }
        }
    }
    if let Some(items) = doc.get("relations") {
        for (i, edge) in errors.array(items, "/relations").iter().enumerate() {
            let p = format!("/relations/{i}");
            let endpoints = ["sourceNodeId", "targetNodeId"];
            if !errors.fields(
                edge,
                &p,
                &endpoints,
                &[
                    "id",
                    "kind",
                    "perspective",
                    "source",
                    "evidence",
                    "authority",
                    "confidence",
                    "metadata",
                ],
            ) {
                continue;
            }
            errors.strings(
                edge,
                &p,
                &["id", "kind", "sourceNodeId", "targetNodeId", "authority"],
                &endpoints,
            );
            errors.records(edge, &p);
            for (key, role) in endpoints.into_iter().zip(["source", "target"]) {
                if let Some(id) = edge[key].as_str()
                    && !nodes.contains(id)
                {
                    errors.add(
                        &pointer(&p, key),
                        &format!("unknown_relation_{role}"),
                        format!("Relation {key} {id:?} does not match a declared node."),
                    );
                }
            }
            if let Some(id) = edge["id"].as_str()
                && !edges.insert(id)
            {
                errors.add(
                    &format!("{p}/id"),
                    "duplicate_relation_id",
                    format!("Duplicate relation id {id:?} is not allowed."),
                );
            }
        }
    }
    errors
        .1
        .sort_by(|a, b| a["path"].as_str().cmp(&b["path"].as_str()));
    errors.1
}

fn trim(value: &mut Value, path: &str, errors: &mut Issues) {
    match value.as_str() {
        Some(s) if !s.trim().is_empty() => *value = json!(s.trim()),
        Some(_) => errors.bad(
            path,
            if path == "/name" {
                "Profile name must be non-empty."
            } else {
                "Expected a non-empty string."
            },
        ),
        None => errors.wrong(path, "Expected a string."),
    }
}

fn strings(value: &mut Value, path: &str, errors: &mut Issues, unique: bool) {
    let Some(entries) = value.as_array_mut() else {
        errors.wrong(path, "Expected an array of strings.");
        return;
    };
    let mut seen = HashSet::new();
    for (i, entry) in entries.iter_mut().enumerate() {
        let p = format!("{path}/{i}");
        trim(entry, &p, errors);
        if unique && !seen.insert(entry.clone()) {
            errors.bad(&p, format!("Duplicate layer {entry} is not allowed."));
        }
    }
}

fn profile_map(name: &str, value: &mut Value, layers: &[Value], errors: &mut Issues) {
    let Some(entries) = value.as_object_mut() else {
        errors.wrong(&format!("/{name}"), format!("{name} must be an object."));
        return;
    };
    for (key, mut entry) in std::mem::take(entries) {
        let p = pointer(&format!("/{name}"), &key);
        if key.trim().is_empty() {
            errors.bad(&p, "Expected a non-empty key.");
        }
        match name {
            "rules" => {
                errors.fields(&entry, &p, &[], &["enabled", "severity", "options"]);
                if entry.get("enabled").is_some_and(|v| !v.is_boolean()) {
                    errors.wrong(&format!("{p}/enabled"), "Rule enabled must be a boolean.");
                }
                if entry
                    .get("severity")
                    .is_some_and(|v| !matches!(v.as_str(), Some("error" | "warning" | "info")))
                {
                    errors.add(
                        &format!("{p}/severity"),
                        "invalid_enum_value",
                        r#"Rule severity must be "error", "warning", or "info"."#,
                    );
                }
            }
            "metrics" => {
                if !entry.is_number() {
                    errors.wrong(&p, format!("Metric {key:?} must be a finite number."));
                }
            }
            "allowedLayerDependencies" => {
                if !layers.iter().any(|l| l == &key) {
                    errors.bad(&p, format!("Undeclared source layer {key:?}."));
                }
                strings(&mut entry, &p, errors, true);
                if let Some(values) = entry.as_array_mut() {
                    for (i, target) in values.iter().enumerate() {
                        if !layers.contains(target) {
                            errors.bad(
                                &format!("{p}/{i}"),
                                format!("Undeclared target layer {target}."),
                            );
                        }
                    }
                    values.sort_by_key(|v| layers.iter().position(|l| l == v));
                }
            }
            _ => {
                strings(&mut entry, &p, errors, false);
                if let Some(values) = entry.as_array_mut() {
                    values.sort_by(|a, b| a.as_str().cmp(&b.as_str()));
                    values.dedup();
                }
            }
        }
        entries.insert(key.trim().to_owned(), entry);
    }
}

pub fn profile(doc: &mut Value) -> Vec<Value> {
    check_profile(doc, true)
}

// Standalone hosts require at least one layer. The Core composition contract
// also supports inventories with no architectural layers (e.g. ownership only).
pub(super) fn check_profile(doc: &mut Value, require_layer: bool) -> Vec<Value> {
    let mut errors = Issues("profile", vec![]);
    let legacy = [
        "architecturalEntropyWeight",
        "dependencyComplexityWeight",
        "domainIntegrityWeight",
        "ownershipCoverageWeight",
        "documentationCompletenessWeight",
        "layerIntegrityWeight",
    ];
    if ["nodeOverrides", "exceptions", "eslint"]
        .iter()
        .any(|k| doc.get(k).is_some())
        || legacy.iter().any(|k| doc["metrics"].get(k).is_some())
    {
        errors.add(
            "/",
            "unsupported_nx_runtime_profile",
            "Use a standalone governance profile without Nx-only overrides or legacy metric weights.",
        );
    }
    if !errors.fields(
        doc,
        "",
        &[
            "name",
            "layers",
            "allowedDomainDependencies",
            "ownership",
            "health",
            "metrics",
        ],
        &["description", "rules", "allowedLayerDependencies"],
    ) {
        return errors.1;
    }
    for key in ["name", "description"] {
        if let Some(v) = doc.get_mut(key) {
            trim(v, &format!("/{key}"), &mut errors);
        }
    }
    if let Some(layers) = doc.get_mut("layers") {
        strings(layers, "/layers", &mut errors, true);
        if require_layer && layers.as_array().is_some_and(Vec::is_empty) {
            errors.bad("/layers", "At least one layer is required.");
        }
    }
    let layers = doc["layers"].clone();
    for key in [
        "rules",
        "allowedLayerDependencies",
        "allowedDomainDependencies",
    ] {
        if let Some(v) = doc.get_mut(key) {
            profile_map(key, v, list(&layers), &mut errors);
        }
    }
    if let Some(owner) = doc.get("ownership") {
        errors.fields(owner, "/ownership", &["required"], &[]);
        if owner.get("required").is_some_and(|v| !v.is_boolean()) {
            errors.wrong(
                "/ownership/required",
                "ownership.required must be a boolean.",
            );
        }
    }
    if let Some(health) = doc.get("health") {
        errors.fields(health, "/health", &["statusThresholds"], &[]);
        if let Some(scores) = health.get("statusThresholds") {
            let path = "/health/statusThresholds";
            let keys = ["goodMinScore", "warningMinScore"];
            errors.fields(scores, path, &keys, &[]);
            for k in keys {
                if scores.get(k).is_some_and(|v| !v.is_number()) {
                    errors.wrong(&pointer(path, k), format!("{k} must be a finite number."));
                }
            }
            if let (Some(good), Some(warning)) =
                (scores[keys[0]].as_f64(), scores[keys[1]].as_f64())
                && warning > good
            {
                errors.bad(path,"health.statusThresholds.warningMinScore must be less than or equal to goodMinScore.");
            }
        }
    }
    if let Some(v) = doc.get_mut("metrics") {
        profile_map("metrics", v, &[], &mut errors);
    }
    // Standalone diagnostics follow profile sections, independent of JSON key order.
    let sections = [
        "name",
        "description",
        "layers",
        "rules",
        "allowedLayerDependencies",
        "allowedDomainDependencies",
        "ownership",
        "health",
        "metrics",
    ];
    errors.1.sort_by_key(|issue| {
        let key = issue["path"].as_str()?.split('/').nth(1)?;
        sections.iter().position(|k| *k == key)
    });
    errors.1
}

pub fn prepare_profile(doc: &mut Value, defaults: Option<Value>) -> Vec<Value> {
    if let Some(defaults) = defaults {
        fill_defaults(doc, &defaults);
    }
    profile(doc)
}

// Only fill missing fields. Explicit values must still pass profile validation.
// Each rule replaces its default as a unit, including its enabled state.
fn fill_defaults(doc: &mut Value, defaults: &Value) {
    if let (Some(map), Some(base)) = (doc.as_object_mut(), defaults.as_object()) {
        for (key, value) in base {
            if let Some(entry) = map.get_mut(key) {
                if matches!(
                    key.as_str(),
                    "ownership" | "health" | "statusThresholds" | "rules"
                ) {
                    fill_defaults(entry, value);
                }
            } else {
                map.insert(key.clone(), value.clone());
            }
        }
    }
}
