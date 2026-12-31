//! Host trust configuration. Nothing read from a pack grants execution authority.
use anarchitects_modeling_core::{ModelProfile, PathSegment};
use anarchitects_modeling_metamodel::*;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::io::{Cursor, Read};
use std::path::Path;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub struct Release {
    pub artifact: &'static str,
    pub method: &'static str,
    pub digest: &'static str,
    example: &'static str,
    profile: &'static str,
}

pub const ODCS: Release = Release {
    artifact: "method-pack-odcs",
    method: "foundation-odcs",
    digest: "22aaa84a1ecd6fc8b4ba8d496ad9a334cef07483dab0d988c0f1193f9961666b",
    example: "examples/order-lines.json",
    profile: "order-lines-profile",
};
pub const ODPS: Release = Release {
    artifact: "method-pack-odps",
    method: "foundation-odps",
    digest: "6398525902bab42db1c0e47b9e0a3a907f6e1b194c4fbd2841d967a4c10c59f3",
    example: "examples/dispatch.json",
    profile: "dispatch-products",
};

pub struct Pack {
    pub example: Value,
    pub provenance: Value,
    rules: Vec<RuleRegistration>,
    profile: ProfileDefinition,
    definitions: Vec<PackDefinition>,
}

pub fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

impl Release {
    pub fn load(&self, directory: &Path) -> Result<Pack> {
        let path = directory.join(format!("{}-0.0.1.zip", self.artifact));
        let mut bytes = Vec::new();
        std::fs::File::open(&path)
            .map_err(|e| format!("{}: {e}", path.display()))?
            .take(65536)
            .read_to_end(&mut bytes)?;
        if digest(&bytes) != self.digest {
            return Err(format!("{} ZIP SHA-256 mismatch", self.artifact).into());
        }
        // Both immutable archives use stored members. Never extract paths to disk.
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes))?;
        let mut read = |name: &str| -> Result<Vec<u8>> {
            let mut data = Vec::new();
            zip.by_name(name)?.read_to_end(&mut data)?;
            Ok(data)
        };
        let manifest = read("manifest.json")?;
        let definition = read("pack.json")?;
        let example = read(self.example)?;
        let pin = PackReference {
            id: self.method.into(),
            version: "1.0.0".into(),
            contract_version: "1".into(),
        };
        let profile = ProfileDefinition {
            identity: ModelProfile {
                id: self.profile.into(),
                version: "1".into(),
            },
            selections: vec![Selection {
                dimension: Dimension::Method,
                pack: pin.clone(),
            }],
        };
        let loaded = load_method_packs(
            &profile,
            &[MethodPackSource {
                artifact_id: self.artifact,
                artifact_version: "0.0.1",
                pin: &pin,
                manifest: &manifest,
                definition: &definition,
            }],
        )
        .map_err(|errors| format!("{}: {errors:?}", self.artifact))?;
        let mut rules = Vec::new();
        if self.method == ODPS.method {
            rules.push(RuleRegistration {
                pack: pin.clone(),
                rule: RuleReference {
                    id: "odps:owned-members".into(),
                    version: "1.0.0".into(),
                    operator: ModelProfile {
                        id: "foundation:member-group".into(),
                        version: "1".into(),
                    },
                },
            });
        }
        let provenance = json!({
            "artifact":self.artifact,"artifactVersion":"0.0.1","zipSha256":self.digest,
            "manifestFormat":1,"dimension":"method","id":pin.id,"version":pin.version,
            "contractVersion":pin.contract_version,"example":self.example,"exampleSha256":digest(&example),
            "registrations":rules.iter().map(|r|json!({"rule":r.rule.id,"version":r.rule.version,
                "operator":r.rule.operator.id,"operatorVersion":r.rule.operator.version})).collect::<Vec<_>>()
        });
        Ok(Pack {
            example: serde_json::from_slice(&example)?,
            provenance,
            profile,
            rules,
            definitions: loaded.packs,
        })
    }
}

fn path(parts: &[PathSegment]) -> Vec<Value> {
    parts
        .iter()
        .map(|p| match p {
            PathSegment::Key(k) => json!(k),
            PathSegment::Index(i) => json!(i),
        })
        .collect()
}

impl Pack {
    // The public codec assesses the complete checkpoint, including structure and rules.
    pub fn assess(&self, snapshot: &Value) -> Result<DecodedDocument> {
        self.assess_with(snapshot, &self.rules)
    }

    pub fn without_registration(&self) -> Result<DecodedDocument> {
        self.assess_with(&self.example, &[])
    }

    fn assess_with(&self, snapshot: &Value, rules: &[RuleRegistration]) -> Result<DecodedDocument> {
        let envelope = json!({"format":DOCUMENT_ENVELOPE_FORMAT,"envelopeVersion":DOCUMENT_ENVELOPE_VERSION,
            "checkpoint":{"snapshot":snapshot,"commands":[]}});
        let theme = HostTheme {
            id: "orchard".into(),
            tokens: Default::default(),
        };
        let context = AssessmentContext {
            packs: &self.definitions,
            validation_rules: rules,
            notations: &[],
            theme: &theme,
        };
        let decoded = decode_document(
            &serde_json::to_vec(&envelope)?,
            &context,
            None,
            DOCUMENT_CODEC_LIMITS,
        )
        .result
        .map_err(|e| format!("{} {:?}: {}", e.code, e.path, e.message))?;
        if decoded.checkpoint.snapshot.profile != self.profile {
            return Err("Snapshot does not select the trusted profile and exact method pin".into());
        }
        Ok(decoded)
    }

    pub fn compare(&self, before: &DecodedDocument, after: &DecodedDocument) -> Result<Value> {
        fn input<'a>(
            pack: &'a Pack,
            doc: &'a DecodedDocument,
        ) -> SemanticComparisonInput<'a, DocumentJson> {
            SemanticComparisonInput {
                snapshot: &doc.checkpoint.snapshot,
                packs: &pack.definitions,
                rules: &pack.rules,
                external_evidence: None,
                unclassified: &[],
            }
        }
        let result = compare_document_snapshots(
            SEMANTIC_COMPARISON_CONTRACT_VERSION,
            SEMANTIC_MODEL_SCOPE,
            &input(self, before),
            &input(self, after),
        );
        if result.coverage.status != SemanticCoverage::Complete
            || !matches!(
                result.status,
                ComparisonStatus::Equivalent | ComparisonStatus::Different
            )
        {
            return Err(format!("Incomplete semantic comparison: {:?}", result.diagnostics).into());
        }
        let changes: Vec<_> = result
            .differences
            .iter()
            .map(|d| {
                json!({
                    "kind": format!("{:?}",d.kind), "section": d.location.section.as_str(),
                    "path": path(&d.location.path),
                    "before": d.before.as_ref().map(value), "after": d.after.as_ref().map(value)
                })
            })
            .collect();
        Ok(
            json!({"contractVersion":result.contract_version,"scope":result.scope,
            "status":format!("{:?}",result.status),"coverage":"complete","excluded":result.coverage.excluded,
            "modelId":result.before.model_id.as_str(),
            "before":result.before.revision.as_str(),"after":result.after.revision.as_str(),"changes":changes}),
        )
    }
}

// Preserve the values supplied by the comparison API without re-diffing them.
fn value(node: &DocumentJson) -> Value {
    match node {
        DocumentJson::Null => Value::Null,
        DocumentJson::Bool(b) => json!(b),
        DocumentJson::Number(n) => json!(n),
        DocumentJson::String(s) => json!(s),
        DocumentJson::Array(items) => Value::Array(items.iter().map(value).collect()),
        DocumentJson::Object(fields) => Value::Object(
            fields
                .iter()
                .map(|(key, item)| (key.clone(), value(item)))
                .collect(),
        ),
    }
}

pub fn evidence(doc: &DecodedDocument) -> Value {
    let model = &doc.checkpoint.snapshot.model;
    let a = &doc.assessment;
    let diagnostics: Vec<_> = a
        .semantic_diagnostics
        .iter()
        .map(|d| {
            json!({
                "code":d.code,"message":d.message,"path":path(&d.location.path)
            })
        })
        .collect();
    json!({"modelId":model.id.as_str(),"revision":model.revision.as_str(),"formatVersion":model.format_version,
        "profile":{"id":model.profile.id,"version":model.profile.version},
        "structure":format!("{:?}",a.structure),"methodValidation":format!("{:?}",a.semantic_status),
        "semanticCoverage":format!("{:?}",a.semantics),"diagnostics":diagnostics})
}

pub fn admitted(doc: &DecodedDocument) -> Result<&anarchitects_modeling_core::ModelDocument> {
    if doc.classification != AssessmentStatus::Valid
        || doc.assessment.semantics != SemanticCoverage::Complete
    {
        return Err(format!("Cannot project this snapshot: {}", evidence(doc)).into());
    }
    Ok(&doc.checkpoint.snapshot.model)
}
