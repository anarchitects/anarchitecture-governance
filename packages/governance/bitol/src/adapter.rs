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
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Product {
    output_ports: Option<Vec<OutputPort>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct OutputPort {
    pub name: String,
    pub version: Option<String>,
    pub contract_id: Option<String>,
    #[serde(flatten)]
    _other: IgnoredAny,
}

pub(super) fn output_ports(bytes: &[u8]) -> Result<Vec<OutputPort>, String> {
    let product: Product = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    let mut ports = product.output_ports.unwrap_or_default();
    ports.sort_by(|a, b| (&a.name, &a.version).cmp(&(&b.name, &b.version)));
    if ports.iter().any(|port| {
        port.name.trim().is_empty() || port.version.as_ref().is_some_and(|v| v.trim().is_empty())
    }) || ports
        .windows(2)
        .any(|p| p[0].name == p[1].name && p[0].version == p[1].version)
    {
        return Err("Blank or duplicate output port identity".into());
    }
    Ok(ports)
}

#[derive(Deserialize)]
struct Contract {
    schema: Option<Vec<Object>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Object {
    name: String,
    logical_type: Option<String>,
    properties: Option<Vec<Property>>,
    #[serde(flatten)]
    _other: IgnoredAny,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Property {
    name: String,
    logical_type: Option<String>,
    #[serde(flatten)]
    _other: IgnoredAny,
}

// An absent collection supplies no evidence of removal. Only an explicit
// list with usable names can establish that a name is missing.
#[derive(serde::Serialize)]
#[serde(tag = "status", content = "logicalType", rename_all = "camelCase")]
pub(super) enum Declaration {
    Missing,
    Incomplete,
    Unsupported(String),
    Scalar(String),
}

fn named<T>(items: Vec<T>, name: impl Fn(&T) -> &str, selected: &str) -> Result<Option<T>, String> {
    let mut found = None;
    for item in items {
        let key = name(&item);
        if key.trim().is_empty() {
            return Err("Blank schema name".into());
        }
        if key == selected {
            if found.is_some() {
                return Err(format!("Ambiguous schema name {selected}"));
            }
            found = Some(item);
        }
    }
    Ok(found)
}

pub(super) fn declaration(bytes: &[u8], field: &crate::Field<'_>) -> Result<Declaration, String> {
    let contract: Contract = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    let Some(schema) = contract.schema else {
        return Ok(Declaration::Incomplete);
    };
    let Some(object) = named(schema, |o| &o.name, field.object)? else {
        return Ok(Declaration::Missing);
    };
    if let Some(t) = object.logical_type
        && t != "object"
    {
        return Ok(Declaration::Unsupported(t));
    }
    let Some(properties) = object.properties else {
        return Ok(Declaration::Incomplete);
    };
    let Some(property) = named(properties, |p| &p.name, field.property)? else {
        return Ok(Declaration::Missing);
    };
    Ok(match property.logical_type {
        None => Declaration::Incomplete,
        Some(t)
            if matches!(
                t.as_str(),
                "string" | "number" | "integer" | "boolean" | "date" | "time" | "timestamp"
            ) =>
        {
            Declaration::Scalar(t)
        }
        Some(t) => Declaration::Unsupported(t),
    })
}
