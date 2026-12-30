//! Project only the declared catalog identities and output links into format 2.
use anarchitects_governance_bitol::Snapshot;
use anarchitects_modeling_core::{
    Container, ElementId, ElementReference, ModelDocument, ModelElement, ModelProfile,
    ModelRelationship, ModelRevision, RelationshipId, validate_model_structure,
};
use serde_json::{Value, json};

pub(super) fn check(
    catalog: &Snapshot<'_>,
    artifacts: &Value,
    references: &Value,
) -> Result<Value, Box<dyn std::error::Error>> {
    let mut model = ModelDocument::new(
        catalog.source_id,
        catalog.workspace_id,
        ModelProfile {
            id: "example.orchard".into(),
            version: "1".into(),
        },
    )?;
    model.revision = ModelRevision::new(catalog.revision)?;
    for item in artifacts["results"].as_array().ok_or("Missing artifacts")? {
        let subject = &item["subject"];
        model.elements.push(ModelElement {
            id: ElementId::new(item["nodeId"].as_str().ok_or("Missing node ID")?)?,
            type_id: subject["kind"].as_str().ok_or("Missing kind")?.into(),
            name: subject["id"].as_str().ok_or("Missing artifact ID")?.into(),
            container: Container::Model(model.id.clone()),
            properties: Default::default(),
        });
    }
    for item in references["results"]
        .as_array()
        .ok_or("Missing references")?
    {
        // Use the declared ID even if Governance could not resolve the target.
        // Dropping unresolved links would make the dangling example look valid.
        let product = item["nodeId"].as_str().ok_or("Missing product ID")?;
        let contract = item["contractId"].as_str().ok_or("Missing contract ID")?;
        let port = &item["port"];
        model.relationships.push(ModelRelationship {
            id: RelationshipId::new(json!([product, port["name"], port["version"]]).to_string())?,
            type_id: "output-contract".into(),
            source: ElementReference {
                model_id: model.id.clone(),
                id: ElementId::new(product)?,
            },
            target: ElementReference {
                model_id: model.id.clone(),
                id: ElementId::new(format!("odcs:{contract}"))?,
            },
            properties: Default::default(),
        });
    }
    let validation = validate_model_structure(&model);
    let diagnostics: Vec<_> = validation
        .diagnostics
        .iter()
        .map(|d| json!({"code":d.code,"message":d.message}))
        .collect();
    Ok(json!({
        "formatVersion":model.format_version,
        "profile":{"id":model.profile.id, "version":model.profile.version},
        "elements":model.elements.len(), "relationships":model.relationships.len(),
        "valid":validation.valid, "diagnostics":diagnostics
    }))
}
