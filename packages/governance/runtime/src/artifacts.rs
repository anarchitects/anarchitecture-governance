use crate::{Error, Result};
use anarchitects_governance_core::normalize_workspace;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    path::Path,
};

/// One host-selected JSON file and its producer's provenance.
/// Several snapshots may share a source ID, but must have distinct workspace IDs.
#[derive(Clone, Copy, Debug)]
pub struct WorkspaceArtifact<'a> {
    pub path: &'a Path,
    pub source_id: &'a str,
    pub revision: &'a str,
    pub authority: &'a str,
}

impl WorkspaceArtifact<'_> {
    fn error(&self, reason: impl std::fmt::Display) -> Error {
        Error::new(
            "workspace_load_failed",
            format!("Cannot load workspace from {:?}: {reason}", self.path),
        )
        .details(json!({"sourceId": self.source_id, "filePath": self.path.to_string_lossy()}))
    }

    fn load(&self) -> Result<(String, Value)> {
        for (field, value) in [
            ("sourceId", self.source_id),
            ("revision", self.revision),
            ("authority", self.authority),
        ] {
            if value.trim().is_empty() {
                return Err(self.error(format!("Missing {field}.")));
            }
        }
        if !fs::metadata(self.path)
            .map_err(|e| self.error(e))?
            .is_file()
        {
            return Err(self.error("Expected a regular file."));
        }
        let bytes = fs::read(self.path).map_err(|e| self.error(e))?;
        let doc: Value = serde_json::from_slice(&bytes).map_err(|e| self.error(e))?;

        // Check producer identifiers before normalization can replace a duplicate
        // record, synthesize a relation ID or supply a default workspace ID.
        let adapter = doc.get("workspaceId").is_some();
        if doc.get("workspace").is_some() || (adapter && doc.get("id").is_some()) {
            return Err(self.error("Expected one canonical workspace or flat adapter result."));
        }
        let key = if adapter { "workspaceId" } else { "id" };
        let id = identifier(&doc[key])
            .ok_or_else(|| self.error(format!("Missing or invalid {key}.")))?
            .to_owned();
        for field in ["nodes", "relations", "capabilities"] {
            if field == "capabilities" && doc.get(field).is_none() {
                continue;
            }
            let records = doc[field]
                .as_array()
                .ok_or_else(|| self.error(format!("Expected a {field} array.")))?;
            let mut seen = HashSet::new();
            for (index, record) in records.iter().enumerate() {
                let id = identifier(&record["id"]).ok_or_else(|| {
                    self.error(format!("Missing or invalid /{field}/{index}/id."))
                })?;
                if !seen.insert(id) {
                    return Err(self.error(format!("Duplicate {field} ID {id:?}.")));
                }
            }
        }
        if doc.get("diagnostics").is_some_and(|d| !d.is_array()) {
            return Err(self.error("Expected a diagnostics array."));
        }
        let workspace = if adapter {
            json!(normalize_workspace(&doc).map_err(|e| self.error(e))?)
        } else {
            // Canonical records, including opaque extensions, pass through intact.
            doc
        };
        Ok((id, workspace))
    }
}

fn identifier(value: &Value) -> Option<&str> {
    value.as_str().filter(|s| !s.trim().is_empty())
}

/// Populate a version 1 environment header with explicitly selected artifacts.
/// The caller supplies `id`, `asOf`, `links` and `requirements` without `inventories`.
/// Returns the environment itself, ordered by workspace ID, or a single error.
/// Core resolves endpoints and evaluates the resulting subject separately.
pub fn load_environment(mut header: Value, sources: &[WorkspaceArtifact<'_>]) -> Result<Value> {
    if header["version"] != 1
        || identifier(&header["id"]).is_none()
        || identifier(&header["asOf"]).is_none()
        || !header["links"].is_array()
        || !header["requirements"].is_array()
        || header.get("inventories").is_some()
        || sources.is_empty()
    {
        return Err(Error::new(
            "invalid_config",
            "Expected a version 1 environment header without inventories and at least one source.",
        ));
    }

    let mut inventories = BTreeMap::new();
    for source in sources {
        let (id, workspace) = source.load()?;
        if inventories.contains_key(&id) {
            return Err(source.error(format!("Duplicate workspace ID {id:?}.")));
        }
        let mut inventory = json!({
            "sourceId": source.source_id,
            "revision": source.revision,
            "authority": source.authority,
        });
        inventory["workspace"] = workspace;
        inventories.insert(id, inventory);
    }
    header["inventories"] = Value::Array(inventories.into_values().collect());
    Ok(header)
}
