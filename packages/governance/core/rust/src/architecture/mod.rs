//! Version 1 realization selection and individual architecture predicates.
//! Inputs are supplied by the caller. No discovery, reconciliation or aggregate
//! compliance decision takes place here.
mod mapping;

use crate::{
    composition::{Index, with_environment},
    policy::dependencies,
    wire::*,
};
use chrono::DateTime;
use mapping::Mapping;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Closed predicate vocabulary. Targets are qualified implementation nodes.
#[derive(Deserialize, Serialize, Debug, PartialEq)]
#[serde(
    tag = "kind",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Predicate {
    RequiredRealization {},
    ForbiddenDependency { target: Value },
    RequiredInterface { target: Value },
    RequiredEvidence { evidence_type: String },
}

/// A waiver preserves the underlying outcome. Only Satisfied asserts compliance.
#[derive(Deserialize, Serialize, Debug, PartialEq, Eq, Clone, Copy)]
#[serde(rename_all = "kebab-case")]
pub enum Outcome {
    Satisfied,
    Violated,
    Partial,
    Unverified,
    NotApplicable,
    Waived,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Plan {
    version: u32,
    mappings: Vec<Mapping>,
    expectations: Vec<Expectation>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Source {
    source_id: String,
    revision: String,
    reference: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Evidence {
    requirement_id: String,
    reference: Value,
    evidence_id: String,
    source_id: String,
    revision: String,
    capability_id: String,
    version: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Waiver {
    id: String,
    authority: String,
    expires_at: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Expectation {
    id: String,
    version: String,
    source: Source,
    subject: Value,
    mapping_id: String,
    environment_id: String,
    target_workspace_id: String,
    authority: String,
    approval_state: String,
    predicate: Predicate,
    evidence: Evidence,
    diagnostic_ref: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    waiver: Option<Waiver>,
}

type Check<T> = Result<T, &'static str>;

fn observed(record: &Value) -> bool {
    matches!(field(record, "authority"), "discovered" | "authoritative")
}

impl Evidence {
    fn observation<'a>(
        &self,
        index: &'a Index,
        coverage: &Value,
        link: &Value,
        env: &Value,
    ) -> Check<&'a Value> {
        let requirement = &coverage["requirement"];
        if requirement.is_null() {
            return Err("missing-requirement");
        }
        if requirement["reference"] != self.reference
            || requirement["evidenceId"] != self.evidence_id
            || requirement["capabilityId"] != self.capability_id
            || requirement["version"] != self.version
        {
            return Err("wrong-requirement");
        }
        let (inventory, record) = index.resolve(&self.reference)?;
        let producer = inventory.original;
        if producer["sourceId"] != self.source_id
            || !observed(producer)
            || (record.get("authority").is_some() && !observed(record))
        {
            return Err("wrong-evidence-source");
        }
        if producer["revision"] != self.revision {
            return Err("stale-evidence");
        }
        if coverage["status"] != "covered" {
            return Err("coverage-gap");
        }
        // An unavailable adapter may still have left an old, structurally valid report.
        let capability = inventory
            .capabilities
            .get(self.capability_id.as_str())
            .ok_or("missing-capability")?;
        if let Some(status) = capability.get("status") {
            match status.as_str() {
                Some("available") => {}
                Some("unsupported") => return Err("unsupported-capability"),
                Some("inaccessible") => return Err("inaccessible-capability"),
                Some("stale") => return Err("stale-capability"),
                _ => return Err("unavailable-capability"),
            }
        }
        let item = list(&record["evidence"])
            .iter()
            .find(|e| e["id"] == self.evidence_id)
            .ok_or("missing-evidence")?;
        if item.get("authority").is_some() && !observed(item) {
            return Err("wrong-evidence-source");
        }
        let meta = &item["metadata"];
        if meta["environmentId"] != env["id"] || meta["subject"] != link["to"] {
            return Err("wrong-evidence-scope");
        }
        if meta["revision"] != link["qualification"]["targetRevision"] {
            return Err("stale-evidence");
        }
        match field(meta, "status") {
            "complete" => Ok(item),
            "unsupported" => Err("unsupported-evidence"),
            "inaccessible" => Err("inaccessible-evidence"),
            "stale" => Err("stale-evidence"),
            _ => Err("insufficient-evidence"),
        }
    }
}

impl Predicate {
    fn evaluate(&self, index: &Index, subject: &Value, observation: &Value) -> Check<Outcome> {
        use Outcome::*;
        let meta = &observation["metadata"];
        if let Self::RequiredEvidence { evidence_type } = self {
            if observation["type"] != *evidence_type {
                return Err("wrong-evidence-type");
            }
            return match field(meta, "conclusion") {
                "success" => Ok(Satisfied),
                "failure" => Ok(Violated),
                "partial" => Ok(Partial),
                _ => Err("unknown-conclusion"),
            };
        }
        if observation["type"] != "implementation-scan" {
            return Err("wrong-evidence-type");
        }
        let (target, forbidden) = match self {
            Self::RequiredRealization {} => {
                return match meta["present"].as_bool() {
                    Some(true) => Ok(Satisfied),
                    Some(false) => Ok(Violated),
                    None => Err("unknown-presence"),
                };
            }
            Self::ForbiddenDependency { target } => (target, true),
            Self::RequiredInterface { target } => (target, false),
            Self::RequiredEvidence { .. } => unreachable!(),
        };
        if target["workspaceId"] != subject["workspaceId"]
            || !target["nodeId"].is_string()
            || !subject["nodeId"].is_string()
        {
            return Err("wrong-predicate-scope");
        }
        let (inventory, _) = index.resolve(target)?;
        let workspace = &inventory.original["workspace"];
        let kind = if forbidden { "dependency" } else { "exposes" };
        // Absence is meaningful only in an explicitly complete observation.
        if meta["present"] != true || !strings(&meta["completeRelations"]).any(|k| k == kind) {
            return Err("incomplete-relations");
        }
        let matches = |r: &Value| {
            r["sourceNodeId"] == subject["nodeId"] && r["targetNodeId"] == target["nodeId"]
        };
        let found = if forbidden {
            dependencies(workspace).any(matches)
        } else {
            list(&workspace["relations"])
                .iter()
                .any(|r| r["kind"] == kind && matches(r))
        };
        Ok(if found == forbidden {
            Violated
        } else {
            Satisfied
        })
    }
}

impl Expectation {
    fn check(
        &self,
        index: &Index,
        env: &Value,
        mapping: &Value,
        coverage: &Value,
    ) -> Check<Outcome> {
        if self.environment_id != env["id"] {
            return Ok(Outcome::NotApplicable);
        }
        if self.authority != "authoritative" || self.approval_state != "approved" {
            return Err("unapproved-expectation");
        }
        let (origin, _) = index.resolve(&self.subject)?;
        if origin.original["sourceId"] != self.source.source_id
            || origin.original["revision"] != self.source.revision
        {
            return Err("wrong-intent-revision");
        }
        if mapping["status"] != "verified" {
            return Err("unverified-mapping");
        }
        let link = &mapping["selected"];
        if link["from"] != self.subject || link["to"]["workspaceId"] != self.target_workspace_id {
            return Err("wrong-mapping-scope");
        }
        let (implementation, artifact) = index.resolve(&link["to"])?;
        if !observed(implementation.original)
            || (artifact.get("authority").is_some() && !observed(artifact))
        {
            return Err("unobserved-implementation");
        }
        let observation = self.evidence.observation(index, coverage, link, env)?;
        self.predicate.evaluate(index, &link["to"], observation)
    }

    fn assess(
        &self,
        index: &Index,
        env: &Value,
        mapping: &Value,
        coverage: &Value,
    ) -> Result<Value, EvaluationError> {
        let result = self.check(index, env, mapping, coverage);
        let base = result.unwrap_or(Outcome::Unverified);
        let mut status = base;
        if let Some(waiver) = &self.waiver {
            let time = |s: &str| {
                DateTime::parse_from_rfc3339(s).map_err(|_| {
                    EvaluationError::invalid("Expected an RFC 3339 instant with offset.")
                })
            };
            if time(&waiver.expires_at)? > time(field(env, "asOf"))?
                && waiver.authority == "authoritative"
                && matches!(base, Outcome::Violated | Outcome::Partial)
            {
                status = Outcome::Waived;
            }
        }
        Ok(json!({
            "expectation":self, "status":status, "baseStatus":base,
            "diagnostic":result.err(), "coverageGaps":coverage["gaps"],
            "linkId":mapping["selected"]["id"], "implementation":mapping["selected"]["to"]
        }))
    }
}

fn has_blank(value: &Value) -> bool {
    match value {
        Value::String(s) => s.trim().is_empty(),
        Value::Array(values) => values.iter().any(has_blank),
        Value::Object(fields) => fields.values().any(has_blank),
        _ => false,
    }
}

/// Evaluate a version 1 plan against a composition request containing only
/// `environment`. Invalid compositions retain their original diagnostics.
/// Results are ordered by mapping and expectation ID, independently of input order.
pub fn assess(input: &Value, plan: &Value) -> Result<Value, EvaluationError> {
    if has_blank(plan) {
        return Err(EvaluationError::invalid(
            "Expected nonblank architecture identifiers.",
        ));
    }
    let mut plan: Plan = serde_json::from_value(plan.clone())
        .map_err(|e| EvaluationError::invalid(format!("Invalid architecture plan: {e}")))?;
    if plan.version != 1 {
        return Err(EvaluationError::invalid(
            "Expected architecture plan version 1.",
        ));
    }
    let mut ids = BTreeSet::new();
    if plan.mappings.iter().any(|m| !ids.insert(&m.id)) {
        return Err(EvaluationError::invalid("Duplicate mapping ID."));
    }
    plan.expectations.sort_by(|a, b| a.id.cmp(&b.id));
    if plan.expectations.windows(2).any(|p| p[0].id == p[1].id) {
        return Err(EvaluationError::invalid("Duplicate expectation ID."));
    }
    with_environment(input, |index, report| {
        let env = &report["environment"];
        let links = list(&env["links"])
            .iter()
            .map(|l| (field(l, "id"), l))
            .collect();
        let coverage: BTreeMap<_, _> = list(&report["coverage"])
            .iter()
            .map(|c| (field(&c["requirement"], "id"), c))
            .collect();
        let mappings: BTreeMap<_, _> = plan
            .mappings
            .iter()
            .map(|m| (m.id.as_str(), m.select(index, &links)))
            .collect();
        let mut outcomes = Vec::new();
        for expectation in &plan.expectations {
            let mapping = mappings
                .get(expectation.mapping_id.as_str())
                .unwrap_or(&Value::Null);
            let evidence = coverage
                .get(expectation.evidence.requirement_id.as_str())
                .copied()
                .unwrap_or(&Value::Null);
            outcomes.push(expectation.assess(index, env, mapping, evidence)?);
        }
        let findings: Vec<_> = outcomes
            .iter()
            .filter(|o| !matches!(field(o, "status"), "satisfied" | "not-applicable"))
            .collect();
        Ok(
            json!({"version":1,"environmentId":env["id"],"asOf":env["asOf"],
            "mappings":mappings.values().collect::<Vec<_>>(), "outcomes":outcomes,"findings":findings}),
        )
    })
}
