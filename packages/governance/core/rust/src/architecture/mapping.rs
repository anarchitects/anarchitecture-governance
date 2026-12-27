//! Selection is per declared mapping, never a global one-to-one assignment.
use super::*;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Mapping {
    pub id: String,
    from: Value,
    target_workspace_id: String,
    candidate_ids: Vec<String>,
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Rank {
    Explicit,
    Metadata,
    Convention,
}

fn present(value: &Value) -> bool {
    value.as_str().is_some_and(|s| !s.trim().is_empty())
}

impl Mapping {
    fn rank(&self, index: &Index, link: &Value) -> Result<Rank, &'static str> {
        if link.is_null() {
            return Err("missing-link");
        }
        if link["kind"] != "implemented-by" {
            return Err("unsupported-link");
        }
        if link["from"] != self.from {
            return Err("wrong-source");
        }
        if link["to"]["workspaceId"] != self.target_workspace_id {
            return Err("wrong-workspace");
        }
        let (source, _) = index.resolve(&self.from)?;
        let (target, artifact) = index.resolve(&link["to"])?;
        let q = &link["qualification"];
        if !present(&q["algorithmVersion"])
            || !q["confidence"]
                .as_f64()
                .is_some_and(|c| (0.0..=1.0).contains(&c))
            || !present(&q["sourceRevision"])
            || !present(&q["targetRevision"])
        {
            return Err("invalid-qualification");
        }
        if q["sourceRevision"] != source.original["revision"]
            || q["targetRevision"] != target.original["revision"]
        {
            return Err("stale-link");
        }
        if let Some(range) = q.get("versionRange") {
            let (Some(min), Some(end)) = (range["min"].as_u64(), range["before"].as_u64()) else {
                return Err("unsupported-version-range");
            };
            if min >= end || range.as_object().is_none_or(|r| r.len() != 2) {
                return Err("unsupported-version-range");
            }
            let version = artifact["metadata"]["version"]
                .as_u64()
                .ok_or("missing-version")?;
            if !(min..end).contains(&version) {
                return Err("stale-link");
            }
        }
        if link["authority"] == "inferred" || q["method"] == "inferred" {
            return Err("proposal");
        }
        match (
            field(q, "method"),
            field(q, "reviewState"),
            field(link, "authority"),
        ) {
            ("explicit", "approved", "authoritative" | "intended") if present(&q["reviewId"]) => {
                Ok(Rank::Explicit)
            }
            ("metadata", "validated", "authoritative" | "discovered")
                if present(&q["validationId"]) =>
            {
                Ok(Rank::Metadata)
            }
            ("convention", "configured", "authoritative" | "intended")
                if present(&q["configurationId"]) =>
            {
                Ok(Rank::Convention)
            }
            (_, "rejected", _) => Err("rejected-link"),
            (_, "proposed", _) => Err("proposal"),
            ("explicit" | "metadata" | "convention", ..) => Err("unapproved-link"),
            _ => Err("unsupported-method"),
        }
    }

    pub fn select(&self, index: &Index, links: &BTreeMap<&str, &Value>) -> Value {
        let mut counts = BTreeMap::new();
        for id in &self.candidate_ids {
            *counts.entry(id.as_str()).or_insert(0) += 1;
        }
        let mut diagnostics = Vec::new();
        let mut candidates = Vec::new();
        let mut eligible = BTreeMap::<Rank, Vec<&Value>>::new();
        let mut invalid = false;
        for (id, count) in counts {
            let link = links.get(id).copied().unwrap_or(&Value::Null);
            if !link.is_null() {
                candidates.push(link);
            }
            if count > 1 {
                invalid = true;
                diagnostics.push(json!({"code":"duplicate-link","linkId":id}));
                continue;
            }
            match self.rank(index, link) {
                Ok(rank) => eligible.entry(rank).or_default().push(link),
                Err(code) => {
                    // A broken candidate must not silently promote a weaker alternative.
                    invalid |= !matches!(code, "proposal" | "rejected-link");
                    diagnostics.push(json!({"code":code,"linkId":id}));
                }
            }
        }
        let mut selected = None;
        if self.candidate_ids.is_empty() {
            diagnostics.push(json!({"code":"missing-mapping"}));
        } else if let Some((rank, best)) = eligible.first_key_value() {
            if best.len() > 1 {
                let code = if best.iter().all(|l| l["to"] == best[0]["to"]) {
                    "duplicate-link"
                } else if *rank == Rank::Explicit {
                    "conflicting-links"
                } else {
                    "ambiguous-links"
                };
                diagnostics.push(json!({"code":code, "linkIds":best.iter().map(|l| &l["id"]).collect::<Vec<_>>()}));
            } else if !invalid {
                selected = Some(best[0]);
            }
        }
        json!({
            "id":self.id, "from":self.from, "targetWorkspaceId":self.target_workspace_id,
            "status":if selected.is_some() {"verified"} else {"unverified"},
            "selected":selected, "candidates":candidates, "diagnostics":diagnostics
        })
    }
}
