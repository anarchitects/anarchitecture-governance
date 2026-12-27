//! An original synthetic Method Pack using the public Modeling crates.
use super::*;
use anarchitects_governance_architecture::modeling::{MethodMap, project};
use anarchitects_modeling_core::*;
use anarchitects_modeling_metamodel::*;

fn fixture() -> (DocumentSnapshot<()>, Review, MethodMap, PackDefinition) {
    let identity = ModelProfile {
        id: "sample:architecture".into(),
        version: "1".into(),
    };
    let pin = PackReference {
        id: "sample:generation".into(),
        version: "1.3.0".into(),
        contract_version: "1".into(),
    };
    let mut model = ModelDocument::new("design", "Generation", identity.clone()).unwrap();
    model.revision = ModelRevision::new("design-4").unwrap();
    let mut types = Vec::new();
    let mut mapping = MethodMap {
        id: "sample:projection".into(),
        version: "2.1".into(),
        pack: pin.clone(),
        elements: Default::default(),
        relationships: Default::default(),
    };
    for (id, kind) in [
        ("generate", "capability"),
        ("engine", "component"),
        ("delivery", "service"),
        ("port", "interface"),
    ] {
        let type_id = format!("sample:{kind}");
        types.push(TypeDefinition {
            id: type_id.clone(),
            shape: TypeShape::Element,
            properties: vec![],
            constraints: vec![],
        });
        mapping.elements.insert(type_id.clone(), kind.into());
        model.elements.push(ModelElement {
            id: ElementId::new(id).unwrap(),
            type_id,
            name: kind.into(),
            container: Container::Model(model.id.clone()),
            properties: Default::default(),
        });
    }
    let reference = |id: &str| ElementReference {
        model_id: model.id.clone(),
        id: ElementId::new(id).unwrap(),
    };
    let endpoint = |role: &str, kind: &str| EndpointRole {
        role: format!("sample:{role}"),
        types: vec![TypeReference {
            pack: pin.clone(),
            kind: TypeKind::Element,
            id: format!("sample:{kind}"),
        }],
    };
    for (id, kind, source, target, from, to) in [
        (
            "provides",
            "realizes",
            "component",
            "capability",
            "engine",
            "generate",
        ),
        ("api", "exposes", "service", "interface", "delivery", "port"),
    ] {
        let type_id = format!("sample:{kind}");
        mapping.relationships.insert(type_id.clone(), kind.into());
        types.push(TypeDefinition {
            id: type_id.clone(),
            shape: TypeShape::Relationship {
                endpoint_pairs: vec![EndpointPair {
                    source: endpoint("from", source),
                    target: endpoint("to", target),
                }],
            },
            properties: vec![],
            constraints: vec![],
        });
        model.relationships.push(ModelRelationship {
            id: RelationshipId::new(id).unwrap(),
            type_id,
            source: reference(from),
            target: reference(to),
            properties: Default::default(),
        });
    }
    let pack = PackDefinition {
        pin: pin.clone(),
        display_name: "Sample method".into(),
        implementation: Implementation::Complete,
        dimensions: vec![Dimension::Method],
        requires: vec![],
        conflicts: vec![],
        types,
        constraints: vec![],
        extensions: vec![],
        additive_profile: None,
    };
    let profile = ProfileDefinition {
        identity,
        selections: vec![Selection {
            dimension: Dimension::Method,
            pack: pin,
        }],
    };
    let elements = ["first", "second"]
        .into_iter()
        .map(|id| ElementOccurrence {
            id: ElementOccurrenceId::new(id).unwrap(),
            target: reference("engine"),
            bounds: ViewBounds {
                x: 0.,
                y: 0.,
                width: 1.,
                height: 1.,
            },
            overrides: Default::default(),
            accessibility: OccurrenceAccessibility {
                label: "Engine".into(),
                description: None,
            },
        })
        .collect();
    let view = DiagramView {
        id: ViewId::new("overview").unwrap(),
        model_id: model.id.clone(),
        name: "Overview".into(),
        elements,
        connectors: vec![],
    };
    let snapshot = DocumentSnapshot {
        model,
        profile,
        views: vec![view],
        constraints: vec![],
        extensions: vec![],
        notation_bindings: vec![],
    };
    (
        snapshot,
        Review {
            source_kind: "modeling".into(),
            approval_id: "signoff-4".into(),
            ..review()
        },
        mapping,
        pack,
    )
}

#[test]
fn validate_real_pack_and_preserve_distinct_views_without_creating_entities() {
    let (mut snapshot, approval, mapping, pack) = fixture();
    let registry = [pack];
    let input = snapshot.clone();
    let inventory = project(&snapshot, &approval, &mapping, &registry, &[]).unwrap();
    assert_eq!(snapshot, input);
    let workspace = &inventory["workspace"];
    assert_eq!(workspace["nodes"].as_array().unwrap().len(), 4);
    let source = &workspace["metadata"]["source"];
    assert_eq!(
        source["views"]["overview"]["elements"],
        json!({"first":"engine","second":"engine"})
    );
    assert_eq!(
        workspace["diagnostics"][0]["code"],
        "presentation-not-projected"
    );
    assert_eq!(source["modelId"], "design");
    assert_eq!(
        source["pack"],
        json!({"id":"sample:generation","version":"1.3.0","contractVersion":"1"})
    );
    assert_eq!(
        source["mapping"],
        json!({"id":"sample:projection","version":"2.1"})
    );
    assert_eq!(
        workspace["relations"][0]["metadata"]["typeId"],
        "sample:exposes"
    );
    assert_eq!(workspace["relations"][0]["source"]["reference"], "api");
    assert_eq!(inventory["revision"], "design-4");
    let report = check(&generation(inventory.clone()), &rules());
    assert_eq!(report["outcomes"].as_array().unwrap().len(), 5);
    assert_eq!(report["findings"], json!([]));
    snapshot.model.elements.reverse();
    snapshot.views[0].elements.reverse();
    let reordered = project(&snapshot, &approval, &mapping, &registry, &[]).unwrap();
    assert_eq!(inventory.to_string(), reordered.to_string());
    snapshot.model.elements[3].name = "Renamed generator".into();
    let renamed = project(&snapshot, &approval, &mapping, &registry, &[]).unwrap();
    assert_eq!(report, check(&generation(renamed), &rules()));
}

#[test]
fn missing_ambiguous_or_incompatible_semantics_cannot_admit_intent() {
    let (mut snapshot, approval, mut mapping, pack) = fixture();
    let registry = [pack.clone()];
    assert_eq!(
        project(&snapshot, &approval, &mapping, &[], &[])
            .unwrap_err()
            .code,
        "missing-pack"
    );
    assert_eq!(
        project(&snapshot, &approval, &mapping, &[pack.clone(), pack], &[])
            .unwrap_err()
            .code,
        "ambiguous-pack"
    );
    mapping.pack.version = "1.3.1".into();
    assert_eq!(
        project(&snapshot, &approval, &mapping, &registry, &[])
            .unwrap_err()
            .code,
        "unsupported-mapping"
    );
    mapping.pack.version = "1.3.0".into();
    snapshot.model.relationships[0].target.id = ElementId::new("port").unwrap();
    let rejected = project(&snapshot, &approval, &mapping, &registry, &[]).unwrap_err();
    assert_eq!(rejected.code, "invalid-source");
    assert!(rejected.reference.contains("validation.endpoint-pair"));
    snapshot.model.relationships[0].target.model_id = ModelId::new("other").unwrap();
    assert_eq!(
        project(&snapshot, &approval, &mapping, &registry, &[])
            .unwrap_err()
            .code,
        "external-reference"
    );
}

#[test]
fn reject_ambiguous_ids_missing_type_maps_and_unvalidated_enrichments() {
    let (mut snapshot, approval, mut mapping, pack) = fixture();
    let registry = [pack];
    snapshot
        .model
        .elements
        .push(snapshot.model.elements[0].clone());
    assert_eq!(
        project(&snapshot, &approval, &mapping, &registry, &[])
            .unwrap_err()
            .code,
        "ambiguous-identity"
    );
    snapshot.model.elements.pop();
    mapping.elements.remove("sample:component");
    assert_eq!(
        project(&snapshot, &approval, &mapping, &registry, &[])
            .unwrap_err()
            .code,
        "unsupported-type"
    );
    snapshot.extensions.push(ExtensionEnvelope {
        pack: mapping.pack.clone(),
        extension: ModelProfile {
            id: "extra".into(),
            version: "1".into(),
        },
        payload: (),
    });
    assert_eq!(
        project(&snapshot, &approval, &mapping, &registry, &[])
            .unwrap_err()
            .code,
        "unsupported-enrichment"
    );
}
