use crate::{Artifact, EXTENSION, Snapshot, VERSION};
use serde::{Deserialize, de::IgnoredAny};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

// Read only the common header and declared team. Typed fields reject
// duplicate keys, including conflicting artifact identities. Flattening
// the rest requires objects (Serde also accepts positional arrays otherwise).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Document {
    api_version: String,
    kind: String,
    id: String,
    version: String,
    team: Option<Team>,
    #[serde(flatten)]
    _other: IgnoredAny,
}

#[derive(Deserialize)]
struct Team {
    name: Option<String>,
    #[serde(flatten)]
    _other: IgnoredAny,
}

pub(super) fn extract(snapshot: &Snapshot<'_>, artifact: &Artifact<'_>) -> Result<Value, String> {
    let digest = format!("{:x}", Sha256::digest(artifact.bytes));
    if digest != artifact.sha256 {
        return Err("Artifact SHA-256 mismatch".into());
    }
    let doc: Document = serde_json::from_slice(artifact.bytes).map_err(|e| e.to_string())?;
    let standard = match (doc.kind.as_str(), doc.api_version.as_str()) {
        ("DataContract", "v3.2.0") => "odcs",
        ("DataProduct", "v1.1.0") => "odps",
        _ => return Err(format!("Unsupported {} {}", doc.kind, doc.api_version)),
    };
    if [doc.id.as_str(), doc.version.as_str(), artifact.pack_id]
        .iter()
        .any(|s| s.trim().is_empty())
        || semver::Version::parse(artifact.pack_version).is_err()
        || !artifact
            .pack_contract_version
            .split('.')
            .all(|part| !part.is_empty() && part.bytes().all(|c| c.is_ascii_digit()))
    {
        return Err("Expected artifact identity, version and exact method pack pins".into());
    }
    let key = format!("{standard}:{}", doc.id);
    let subject = json!({
        "kind":doc.kind, "apiVersion":doc.api_version, "id":doc.id, "version":doc.version,
        "sourceId":snapshot.source_id, "revision":snapshot.revision, "sha256":digest,
        "methodPack":{"id":artifact.pack_id, "version":artifact.pack_version,
                      "contractVersion":artifact.pack_contract_version}
    });
    let mut node = json!({
        "id":key, "kind":"asset", "authority":"documented",
        "source":{"id":snapshot.source_id,"name":snapshot.source_id},
        "extensions":{(EXTENSION):{"extensionId":EXTENSION, "contractVersion":VERSION, "data":subject}},
        "evidence":[{"id":format!("sha256:{digest}"), "type":"document", "source":snapshot.source_id,
                     "reference":doc.id, "authority":"documented",
                     "metadata":{"revision":snapshot.revision,"observedAt":snapshot.observed_at}}]
    });
    if let Some(name) = doc
        .team
        .and_then(|team| team.name)
        .filter(|s| !s.trim().is_empty())
    {
        node["ownership"] = json!({"team":name, "source":snapshot.source_id});
    }
    Ok(node)
}

// Parse these projections only on request. The team check accepts documents
// with other port and schema shapes, and does not validate those fields.
pub(crate) mod odcs;
pub(crate) mod odps;
