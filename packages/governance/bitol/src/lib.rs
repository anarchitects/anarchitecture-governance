//! Project pinned Bitol documents into a single Governance inventory.
//! The caller owns source selection, authentication, timestamps and I/O.

mod adapter;
mod extension;

use anarchitects_governance_core::{composition::assess_subject, normalize_workspace};
use chrono::DateTime;
use serde_json::{Value, json};
use std::collections::BTreeSet;

const EXTENSION: &str = "bitol:artifact";
const VERSION: &str = "1";

/// A host-selected document and its independent pins. The method pack is a
/// reference only. Neither its contents nor validation claims come from the file.
#[derive(Clone, Copy)]
pub struct Artifact<'a> {
    pub bytes: &'a [u8],
    pub sha256: &'a str,
    pub pack_id: &'a str,
    pub pack_version: &'a str,
    pub pack_contract_version: &'a str,
}

/// One immutable source snapshot, selected independently of the assessment time.
pub struct Snapshot<'a> {
    pub workspace_id: &'a str,
    pub source_id: &'a str,
    pub revision: &'a str,
    pub observed_at: &'a str,
    pub artifacts: &'a [Artifact<'a>],
}

/// Run Core's team presence check once. Inspect each validation result even
/// when Core reports complete coverage of the selected source evidence.
pub fn assess(snapshot: &Snapshot<'_>, as_of: &str) -> Result<Value, String> {
    let observed = DateTime::parse_from_rfc3339(snapshot.observed_at)
        .map_err(|_| "Invalid observation time")?;
    let assessed = DateTime::parse_from_rfc3339(as_of).map_err(|_| "Invalid assessment time")?;
    if observed > assessed {
        return Err("Observation follows assessment".into());
    }
    let id = snapshot.workspace_id;
    if [id, snapshot.source_id, snapshot.revision]
        .iter()
        .any(|s| s.trim().is_empty())
        || snapshot.artifacts.is_empty()
    {
        return Err("Expected workspace, source, revision and artifacts".into());
    }

    let mut ids = BTreeSet::new();
    let mut nodes = Vec::new();
    let mut requirements = Vec::new();
    for artifact in snapshot.artifacts {
        let node = adapter::extract(snapshot, artifact)?;
        // Normalization would silently keep the last occurrence.
        let key = node["id"].as_str().expect("adapter supplies a string ID");
        if !ids.insert(key.to_owned()) {
            return Err(format!("Duplicate artifact {key}"));
        }
        requirements.push(json!({
            "id":key, "reference":{"workspaceId":id, "nodeId":key},
            "capabilityId":EXTENSION, "version":VERSION, "evidenceId":node["evidence"][0]["id"]
        }));
        nodes.push(node);
    }
    let workspace = normalize_workspace(&json!({
        "workspaceId":id, "workspaceName":id, "nodes":nodes, "relations":[],
        "capabilities":[{"id":EXTENSION, "version":VERSION, "producer":"governance-bitol"}]
    }))
    .map_err(|e| e.to_string())?;
    let mut report = assess_subject(&json!({"environment":{
        "version":1, "id":id, "asOf":as_of, "requirements":requirements, "links":[],
        "inventories":[{
            "sourceId":snapshot.source_id, "revision":snapshot.revision, "authority":"documented",
            "workspace":workspace, "profile":extension::profile()
        }]
    }}))
    .map_err(|e| e.to_string())?;
    if report["status"] != "covered" {
        return Err(format!(
            "Incomplete artifact evidence: {}",
            report["diagnostics"]
        ));
    }
    extension::attribute(&mut report["assessments"][0]["assessment"], as_of)?;
    Ok(report)
}
