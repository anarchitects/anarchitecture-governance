use super::*;
use std::collections::{HashMap, HashSet};

/// Resolve the first populated tier. Conflicting candidates in that tier are
/// ambiguous, and invalid evidence must not silently fall through to inference.
#[derive(Default, Debug)]
pub(super) struct Fact {
    pub values: Vec<String>,
    pub paths: Vec<String>,
    pub invalid: Vec<String>,
    pub raw: Vec<Value>,
}
impl Fact {
    pub fn status(&self) -> &'static str {
        match self.values.len() {
            0 if self.invalid.is_empty() => "unresolved",
            0 => "invalid",
            1 => "resolved",
            _ => "ambiguous",
        }
    }
    pub fn value(&self) -> Option<&str> {
        (self.values.len() == 1).then(|| self.values[0].as_str())
    }
    pub fn yes(&self) -> bool {
        self.value() == Some("true")
    }
    pub fn missing(&self) -> bool {
        self.status() == "unresolved" || self.value() == Some("false")
    }
    fn add(&mut self, path: &str, raw: &Value, value: Option<&str>) {
        self.raw.push(raw.clone());
        if let Some(value) = value {
            self.paths.push(path.into());
            if !self.values.iter().any(|v| v == value) {
                self.values.push(value.into());
            }
        } else {
            self.invalid.push(path.into());
        }
    }
    fn boolean(&mut self, path: &str, value: Option<bool>) {
        self.add(
            path,
            &json!(value),
            value.map(|v| if v { "true" } else { "false" }),
        );
    }
    fn candidate(&mut self, path: &str, value: Option<&Value>, boolean: bool) {
        let Some(v) = value else { return };
        let s = text(v).trim();
        let resolved = if boolean {
            match v.as_bool().or_else(|| s.to_ascii_lowercase().parse().ok()) {
                Some(true) => Some("true"),
                Some(false) => Some("false"),
                None => None,
            }
        } else {
            (!s.is_empty()).then_some(s)
        };
        self.add(path, v, resolved);
    }
    fn metadata(&mut self, data: &Value, path: &str, boolean: bool) {
        let mut v = path.split('.').try_fold(data, |v, k| v.get(k));
        if path.ends_with(".owner")
            && !path.ends_with(".meta.owner")
            && let Some(obj) = v.filter(|v| v.is_object())
        {
            v = obj
                .get("name")
                .filter(|v| !v.is_null())
                .or_else(|| obj.get("team"));
        }
        self.candidate(&format!("metadata.dbt.{path}"), v, boolean);
    }
    fn empty(&self) -> bool {
        self.raw.is_empty()
    }
}

fn data(item: &Value) -> &Value {
    item["extensions"]
        .get(EXTENSION_ID)
        .map(|v| &v["data"])
        .unwrap_or(&item["metadata"]["dbt"])
}
fn is_dbt(node: &Value) -> bool {
    data(node).is_object()
        || node["technology"] == "dbt"
        || node["sourceSystem"] == "dbt"
        || text(&node["kind"]).starts_with("dbt-")
}

fn classification(node: &Value, field: &str) -> Fact {
    let mut fact = Fact::default();
    let d = data(node);
    let canonical = &node["classification"];
    let value = canonical
        .get(field)
        .filter(|v| !text(v).is_empty())
        .or_else(|| {
            canonical
                .get("scope")
                .filter(|v| field == "domain" && !text(v).is_empty())
        });
    fact.candidate(&format!("node.classification.{field}"), value, false);
    let companion = format!("resource.meta.anarchitects.governance.{field}");
    if d["resource"]["meta"]["anarchitects"]["governance"]
        .get(field)
        .is_some()
    {
        fact.metadata(d, &companion, false);
    } else {
        fact.metadata(
            d,
            &format!("resource.resolvedGovernanceMeta.{field}"),
            false,
        );
        fact.metadata(d, &format!("resource.meta.{field}"), false);
    }
    if field == "layer" && fact.empty() {
        for value in strings(&node["tags"])
            .into_iter()
            .filter_map(|s| s.strip_prefix("layer:"))
        {
            fact.candidate("tags", Some(&json!(value)), false);
        }
        if fact.empty() {
            let relation = &d["relation"];
            let path = [
                &relation["originalFilePath"],
                &relation["sourcePath"],
                &relation["path"],
                &node["path"],
                &node["root"],
            ]
            .into_iter()
            .find(|v| !v.is_null())
            .map(text)
            .unwrap_or_default();
            let parts: Vec<_> = path
                .split(['/', '\\'])
                .map(|p| p.trim().to_lowercase())
                .collect();
            for layer in DEFAULT_LAYERS {
                if parts.iter().any(|p| p == layer) {
                    fact.add(
                        "metadata.dbt.relation.originalFilePath",
                        &json!(layer),
                        Some(layer),
                    );
                }
            }
        }
    }
    fact
}

pub(super) fn enrich(workspace: &mut Value) {
    if let Some(nodes) = workspace["nodes"].as_array_mut() {
        for n in nodes.iter_mut().filter(|n| is_dbt(n)) {
            let c = &n["classification"];
            if (c.is_object() || c.is_null())
                && text(&c["domain"]).is_empty()
                && text(&c["scope"]).is_empty()
                && let Some(domain) = classification(n, "domain").value()
            {
                n["classification"]["domain"] = json!(domain);
            }
        }
    }
}

fn property(node: &Value, field: &str, alternatives: &[&str], boolean: bool) -> Fact {
    let mut f = Fact::default();
    if field == "owner.team" {
        f.candidate("node.ownership.team", node["ownership"].get("team"), false);
    }
    if f.empty() {
        f.metadata(
            data(node),
            &format!("resource.meta.anarchitects.governance.{field}"),
            boolean,
        );
    }
    if f.empty() {
        for path in alternatives {
            f.metadata(data(node), &format!("resource.{path}"), boolean);
        }
    }
    f
}
fn presence(d: &Value, field: &str) -> Fact {
    let mut f = Fact::default();
    if let Some(v) = d["validation"].get(field) {
        let flag = match v {
            Value::Bool(b) => Some(*b),
            // dbt emits a contract object even when enforcement is off.
            Value::Object(_) if field == "contract" => v["enforced"].as_bool(),
            Value::Array(a) if field == "tests" => Some(!a.is_empty()),
            Value::String(s) if field == "tests" => Some(!s.trim().is_empty()),
            _ => None,
        };
        f.boolean(field, flag);
    }
    f
}
pub(super) struct Node<'a> {
    pub id: &'a str,
    pub unique: &'a str,
    pub kind: &'a str,
    pub model: bool,
    pub layer: Fact,
    pub domain: Fact,
    pub owner: Fact,
    pub criticality: Fact,
    pub public: bool,
    pub marker: Fact,
    pub approved: bool,
    pub docs: Fact,
    pub tests: Fact,
    pub contract: Fact,
    pub fan_in: usize,
    pub fan_out: usize,
    pub inbound_domains: HashSet<String>,
}
impl<'a> Node<'a> {
    pub fn coverage(&self) -> bool {
        matches!(self.kind, "model" | "source")
    }
    pub fn asset(&self) -> bool {
        matches!(
            self.kind,
            "" | "model"
                | "source"
                | "seed"
                | "snapshot"
                | "exposure"
                | "metric"
                | "semantic_model"
                | "saved_query"
        )
    }
    pub fn contract_target(&self) -> bool {
        self.asset() && self.kind != "source"
    }
    fn new(n: &'a Value) -> Self {
        let d = data(n);
        let id = text(&n["id"]);
        let unique = text(&d["identity"]["uniqueId"]).trim();
        let mut kind = text(&d["identity"]["resourceType"]).trim();
        if kind.is_empty() {
            kind = [unique, id]
                .into_iter()
                .find_map(|s| {
                    if s.starts_with("dbt.project.") {
                        return Some("project");
                    }
                    s.split_once('.').map(|(k, _)| k).filter(|k| {
                        matches!(
                            *k,
                            "model"
                                | "seed"
                                | "snapshot"
                                | "exposure"
                                | "source"
                                | "test"
                                | "metric"
                                | "semantic_model"
                                | "saved_query"
                        )
                    })
                })
                .unwrap_or_default();
        }
        let owner = property(
            n,
            "owner.team",
            &[
                "owner",
                "group",
                "resolvedGovernanceMeta.owner",
                "meta.owner",
            ],
            false,
        );
        let criticality = property(
            n,
            "criticality",
            &["resolvedGovernanceMeta.criticality", "meta.criticality"],
            false,
        );
        let mut marker = property(
            n,
            "publicInterface",
            &["meta.public", "meta.governed"],
            true,
        );
        if marker.empty()
            && strings(&n["tags"])
                .iter()
                .any(|v| matches!(*v, "public" | "published" | "governed"))
        {
            marker.boolean("tags", Some(true));
        }
        let approved = property(
            n,
            "crossDomainApproved",
            &[
                "resolvedGovernanceMeta.crossDomainApproved",
                "meta.crossDomainApproved",
                "meta.governance.crossDomainApproved",
                "meta.lineage.crossDomainApproved",
                "meta.lineage.approved",
            ],
            true,
        )
        .yes();
        let mut docs = Fact::default();
        if let Some(description) = d["documentation"].get("description") {
            docs.boolean(
                "description",
                description.as_str().map(|s| !s.trim().is_empty()),
            );
        }
        for field in ["documentation.hasDescription", "documentation.hasDocs"] {
            docs.metadata(d, field, true);
        }
        Self {
            id,
            unique,
            kind,
            model: kind == "model" || n["kind"] == "dbt-model",
            layer: classification(n, "layer"),
            domain: classification(n, "domain"),
            owner,
            criticality,
            public: marker.yes(),
            marker,
            approved,
            docs,
            tests: presence(d, "tests"),
            contract: presence(d, "contract"),
            fan_in: 0,
            fan_out: 0,
            inbound_domains: HashSet::new(),
        }
    }
    fn mark_tested(&mut self) {
        if self.coverage() {
            self.tests = Fact::default();
            self.tests
                .boolean("runtime.dbt.inferredTestNodeIds", Some(true));
        }
    }
}

pub(super) struct Edge<'a> {
    pub id: &'a str,
    pub source: &'a Node<'a>,
    pub target: &'a Node<'a>,
    pub relation: &'a Value,
}
impl Edge<'_> {
    pub fn key(&self) -> String {
        format!("{}->{}", self.source.id, self.target.id)
    }
    pub fn dependency_type(&self) -> &str {
        let lineage = &data(self.relation)["lineage"];
        [
            &lineage["dependencyKind"],
            &lineage["artifactDependencyKind"],
            &self.relation["kind"],
        ]
        .into_iter()
        .map(text)
        .find(|s| !s.is_empty())
        .unwrap_or_default()
    }
}
const DEFAULT_LAYERS: [&str; 3] = ["staging", "intermediate", "marts"];
pub(super) struct Graph<'a> {
    pub nodes: Vec<Node<'a>>,
    pub profile: &'a Value,
    pub layers: Vec<&'a str>,
    relations: Vec<(usize, usize, &'a Value)>,
}
impl<'a> Graph<'a> {
    pub fn new(workspace: &'a Value, profile: &'a Value) -> Self {
        let mut nodes: Vec<_> = list(&workspace["nodes"])
            .iter()
            .filter(|n| is_dbt(n))
            .map(Node::new)
            .collect();
        let index: HashMap<_, _> = nodes.iter().enumerate().map(|(i, n)| (n.id, i)).collect();
        for test in list(&data(workspace)["testEvidence"]) {
            for id in strings(&test["targetNodeIds"]) {
                if let Some(&i) = index.get(id) {
                    nodes[i].mark_tested();
                }
            }
        }
        let mut relations = vec![];
        for rel in list(&workspace["relations"]) {
            let (Some(&source), Some(&target)) = (
                index.get(text(&rel["sourceNodeId"])),
                index.get(text(&rel["targetNodeId"])),
            ) else {
                continue;
            };
            let kind = data(rel).get("relationKind").unwrap_or(&rel["kind"]);
            if nodes[source].kind == "test"
                && (data(rel).is_object()
                    || matches!(
                        text(kind),
                        "dependency"
                            | "lineage"
                            | "traceability"
                            | "tests"
                            | "exposes"
                            | "uses-package"
                    ))
            {
                nodes[target].mark_tested();
            }
            if !matches!(text(kind), "dependency" | "lineage") {
                continue;
            }
            nodes[source].fan_out += 1;
            nodes[target].fan_in += 1;
            if let Some(domain) = nodes[source].domain.value().map(str::to_owned) {
                nodes[target].inbound_domains.insert(domain);
            }
            relations.push((source, target, rel));
        }
        let mut layers = strings(&profile["layers"]);
        if layers.is_empty() {
            layers.extend(DEFAULT_LAYERS);
        }
        Self {
            nodes,
            relations,
            layers,
            profile,
        }
    }
    pub fn edges(&self) -> impl Iterator<Item = Edge<'_>> {
        self.relations.iter().map(|&(s, t, relation)| Edge {
            id: text(&relation["id"]),
            source: &self.nodes[s],
            target: &self.nodes[t],
            relation,
        })
    }
}
