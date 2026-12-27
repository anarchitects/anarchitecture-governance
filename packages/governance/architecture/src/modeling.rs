//! Projection over the published, typed format-2 document snapshot.
use super::{Diagnostic, Review, error, inventory};
use anarchitects_modeling_core::{Container, validate_views};
use anarchitects_modeling_metamodel::{
    AssessmentStatus, Dimension, DocumentSnapshot, Implementation, ModelValidationInput,
    PackDefinition, PackReference, RuleRegistration, SemanticCoverage, validate_model,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// Trusted extension configuration. Keys are exact producer type IDs.
pub struct MethodMap {
    pub id: String,
    pub version: String,
    pub pack: PackReference,
    pub elements: BTreeMap<String, String>,
    pub relationships: BTreeMap<String, String>,
}

fn mapped<'a>(types: &'a BTreeMap<String, String>, id: &str) -> Result<&'a str, Diagnostic> {
    types
        .get(id)
        .map(String::as_str)
        .filter(|kind| !kind.trim().is_empty())
        .ok_or_else(|| error("unsupported-type", id))
}

/// Validate against the supplied registry before projecting. Unsupported semantics
/// produce diagnostics without an inventory. No input is changed or fetched.
pub fn project<T>(
    snapshot: &DocumentSnapshot<T>,
    review: &Review,
    mapping: &MethodMap,
    registry: &[PackDefinition],
    rules: &[RuleRegistration],
) -> Result<Value, Diagnostic> {
    let model = &snapshot.model;
    let id = model.id.as_str();
    review.check("modeling", id, model.revision.as_str())?;
    if model.format_version != 2 {
        return Err(error("unsupported-source", id));
    }
    let [selection] = snapshot.profile.selections.as_slice() else {
        return Err(error("unsupported-profile", id));
    };
    if selection.dimension != Dimension::Method
        || selection.pack != mapping.pack
        || mapping.id.trim().is_empty()
        || !mapping
            .version
            .split('.')
            .all(|segment| !segment.is_empty() && segment.bytes().all(|c| c.is_ascii_digit()))
    {
        return Err(error("unsupported-mapping", &selection.pack.id));
    }
    let pin = &mapping.pack;
    let mut matching = registry.iter().filter(|pack| pack.pin == *pin);
    let Some(pack) = matching.next() else {
        return Err(error("missing-pack", &pin.id));
    };
    if matching.next().is_some() {
        return Err(error("ambiguous-pack", &pin.id));
    }
    if pack.implementation != Implementation::Complete {
        return Err(error("unsupported-pack", &pin.id));
    }
    if let Some(extension) = snapshot.extensions.first() {
        return Err(error("unsupported-enrichment", &extension.extension.id));
    }
    // Never collapse a foreign endpoint onto an identically named local entity.
    for relation in &model.relationships {
        if relation.source.model_id != model.id || relation.target.model_id != model.id {
            return Err(error("external-reference", relation.id.as_str()));
        }
    }
    let validation = validate_model(&ModelValidationInput {
        model,
        profile: &snapshot.profile,
        registry,
        rules,
        constraints: &snapshot.constraints,
        extensions: &snapshot.extensions,
    });
    if validation.status != AssessmentStatus::Valid
        || validation.semantics != SemanticCoverage::Complete
    {
        let codes: std::collections::BTreeSet<_> = validation
            .diagnostics
            .iter()
            .map(|d| d.code.as_str())
            .collect();
        let code = if codes.contains("model.duplicate-id") {
            "ambiguous-identity"
        } else if validation.status == AssessmentStatus::Invalid {
            "invalid-source"
        } else {
            "unsupported-validation"
        };
        return Err(error(code, codes.into_iter().collect::<Vec<_>>().join(",")));
    }
    if !validation.external_references.is_empty() {
        return Err(error("external-reference", id));
    }
    if let Some(d) = validate_views(model, &snapshot.views).first() {
        return Err(error("invalid-view", d.code));
    }
    if !model.members.is_empty() || !snapshot.constraints.is_empty() {
        return Err(error("unsupported-enrichment", id));
    }
    let mut nodes = Vec::new();
    for element in &model.elements {
        if !matches!(&element.container, Container::Model(m) if *m == model.id)
            || element.properties.iter().next().is_some()
        {
            return Err(error("unsupported-enrichment", element.id.as_str()));
        }
        let kind = mapped(&mapping.elements, &element.type_id)?;
        nodes.push(
            json!({"id":element.id.as_str(),"name":element.name,"kind":kind,
            "metadata":{"typeId":element.type_id}}),
        );
    }
    let mut relations = Vec::new();
    for edge in &model.relationships {
        if edge.properties.iter().next().is_some() {
            return Err(error("unsupported-enrichment", edge.id.as_str()));
        }
        let kind = mapped(&mapping.relationships, &edge.type_id)?;
        relations.push(json!({"id":edge.id.as_str(),"kind":kind,
            "sourceNodeId":edge.source.id.as_str(),"targetNodeId":edge.target.id.as_str(),
            "metadata":{"typeId":edge.type_id}}));
    }
    let mut views = BTreeMap::new();
    for view in &snapshot.views {
        let elements: BTreeMap<_, _> = view
            .elements
            .iter()
            .map(|e| (e.id.as_str(), e.target.id.as_str()))
            .collect();
        let connectors: BTreeMap<_,_> = view.connectors.iter().map(|c| (c.id.as_str(),json!({
            "relationId":c.target.id.as_str(), "from":c.source.id.as_str(),"to":c.destination.id.as_str()
        }))).collect();
        views.insert(
            view.id.as_str(),
            json!({"name":view.name,"elements":elements,"connectors":connectors}),
        );
    }
    let mut diagnostics = Vec::new();
    if !views.is_empty() || !snapshot.notation_bindings.is_empty() {
        diagnostics.push(json!({"code":"presentation-not-projected","modelId":id}));
    }
    inventory(
        review,
        &model.name,
        nodes,
        relations,
        json!({
            "formatVersion":model.format_version,"modelId":id,
            "profile":{"id":model.profile.id,"version":model.profile.version},
            "pack":{"id":pin.id,"version":pin.version,"contractVersion":pin.contract_version},
            "mapping":{"id":mapping.id,"version":mapping.version},
            "validation":{"provider":"anarchitects-modeling-metamodel","version":"0.0.3","semantics":"complete"},
            "views":views
        }),
        diagnostics,
    )
}
