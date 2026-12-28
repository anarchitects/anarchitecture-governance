//! Version 1 realization selection, architecture predicates and reconciliation.
//! The caller supplies all inventories, observations and decisions.
mod drift;
mod mapping;
mod reconciliation;
mod remediation;
pub use drift::{ArchitectureSnapshot, baseline_snapshot, compare_baselines};
use reconciliation::{Stage, Trace};
pub use remediation::propose_remediation;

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
    #[serde(skip_serializing_if = "Option::is_none")]
    max_age_seconds: Option<u32>,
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
    #[serde(skip_serializing_if = "Option::is_none")]
    effective_from: Option<String>,
    predicate: Predicate,
    evidence: Evidence,
    diagnostic_ref: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    waiver: Option<Waiver>,
}

type Check<T> = Result<T, &'static str>;

fn instant(s: &str) -> Result<DateTime<chrono::FixedOffset>, EvaluationError> {
    DateTime::parse_from_rfc3339(s)
        .map_err(|_| EvaluationError::invalid("Expected an RFC 3339 instant with offset."))
}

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
        trace: &mut Trace,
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
        let gap = coverage["status"] != "covered";
        if gap
            && (!trace.detailed
                || strings(&coverage["gaps"])
                    .any(|g| matches!(g, "missing-capability" | "version-mismatch")))
        {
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
        trace.stage = Stage::Evidence;
        if gap {
            return Err("coverage-gap");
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
        if trace.detailed {
            trace.observation = pick(item, &["id", "type", "reference", "source"]);
            trace.observation["metadata"] = pick(
                meta,
                &[
                    "environmentId",
                    "subject",
                    "revision",
                    "observedAt",
                    "status",
                    "present",
                    "conclusion",
                ],
            );
            if let Some(kinds) = meta.get("completeRelations") {
                trace.observation["metadata"]["completeRelations"] =
                    json!(strings(kinds).collect::<BTreeSet<_>>());
            }
        }
        if meta["revision"] != link["qualification"]["targetRevision"] {
            return Err("stale-evidence");
        }
        match field(meta, "status") {
            "complete" => {
                if let Some(seconds) = self.max_age_seconds {
                    let collected =
                        instant(field(meta, "observedAt")).map_err(|_| "unknown-freshness")?;
                    let age = trace.as_of - collected;
                    if age < chrono::TimeDelta::zero() {
                        return Err("future-evidence");
                    }
                    if age > chrono::TimeDelta::seconds(i64::from(seconds)) {
                        return Err("stale-evidence");
                    }
                }
                Ok(item)
            }
            "error" if trace.detailed => Err("retrieval-error"),
            "unknown" if trace.detailed => Err("unknown-evidence"),
            "unsupported" => Err("unsupported-evidence"),
            "inaccessible" => Err("inaccessible-evidence"),
            "stale" => Err("stale-evidence"),
            _ => Err("insufficient-evidence"),
        }
    }
}

impl Predicate {
    fn evaluate(
        &self,
        index: &Index,
        subject: &Value,
        observation: &Value,
        trace: &mut Trace,
    ) -> Check<Outcome> {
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
        let (inventory, endpoint) = index.resolve(target)?;
        if trace.detailed && endpoint.get("authority").is_some() && !observed(endpoint) {
            return Err("unobserved-target");
        }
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
            trace.matching_edges(workspace, dependencies(workspace).filter(|r| matches(r)))?
        } else {
            let edges = list(&workspace["relations"])
                .iter()
                .filter(|r| r["kind"] == kind && matches(r));
            trace.matching_edges(workspace, edges)?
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
        planned: bool,
        trace: &mut Trace,
    ) -> Check<Outcome> {
        if self.environment_id != env["id"] {
            return Ok(Outcome::NotApplicable);
        }
        trace.stage = Stage::Intent;
        if self.authority != "authoritative" || self.approval_state != "approved" {
            return Err("unapproved-expectation");
        }
        let (origin, subject) = index.resolve(&self.subject)?;
        let intended =
            |record: &Value| matches!(field(record, "authority"), "intended" | "authoritative");
        if trace.detailed
            && (!intended(origin.original)
                || (subject.get("authority").is_some() && !intended(subject)))
        {
            return Err("unapproved-intent");
        }
        if origin.original["sourceId"] != self.source.source_id
            || origin.original["revision"] != self.source.revision
        {
            return Err("wrong-intent-revision");
        }
        if planned {
            trace.stage = Stage::Planned;
            return Ok(Outcome::NotApplicable);
        }
        trace.stage = Stage::Mapping;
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
        trace.stage = Stage::Capability;
        let observation = self
            .evidence
            .observation(index, coverage, link, env, trace)?;
        let outcome = self
            .predicate
            .evaluate(index, &link["to"], observation, trace)?;
        trace.stage = Stage::Complete;
        Ok(outcome)
    }

    fn assess(
        &self,
        index: &Index,
        env: &Value,
        mapping: &Value,
        coverage: &Value,
        mut trace: Trace,
    ) -> Result<Value, EvaluationError> {
        let start = self.effective_from.as_deref().map(instant).transpose()?;
        let planned = start.is_some_and(|start| start > trace.as_of);
        let result = self.check(index, env, mapping, coverage, planned, &mut trace);
        let base = result.unwrap_or(Outcome::Unverified);
        let mut status = base;
        if let Some(waiver) = &self.waiver {
            if instant(&waiver.expires_at)? > trace.as_of
                && waiver.authority == "authoritative"
                && matches!(base, Outcome::Violated | Outcome::Partial)
            {
                status = Outcome::Waived;
            }
        }
        let mut outcome = json!({
            "expectation":self, "status":status, "baseStatus":base,
            "diagnostic":result.err(), "coverageGaps":coverage["gaps"],
            "linkId":mapping["selected"]["id"], "implementation":mapping["selected"]["to"]
        });
        if trace.detailed {
            trace.explain(&mut outcome, self, env, mapping);
        }
        Ok(outcome)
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
    run(input, plan, Mode::Assess)
}

/// Reconcile v1 expectations with observed implementation facts. The report
/// adds evidence references, coverage, gap categories and local metric snapshots
/// without computing an aggregate score or mutating the subject.
pub fn reconcile(input: &Value, plan: &Value) -> Result<Value, EvaluationError> {
    run(input, plan, Mode::Reconcile)
}

enum Mode {
    Assess,
    Reconcile,
    Snapshot,
}

fn run(input: &Value, plan: &Value, mode: Mode) -> Result<Value, EvaluationError> {
    let detailed = !matches!(mode, Mode::Assess);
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
    with_environment(input, |index, mut report| {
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
        let as_of = instant(field(env, "asOf"))?;
        for expectation in &plan.expectations {
            let mapping = mappings
                .get(expectation.mapping_id.as_str())
                .unwrap_or(&Value::Null);
            let evidence = coverage
                .get(expectation.evidence.requirement_id.as_str())
                .copied()
                .unwrap_or(&Value::Null);
            outcomes.push(expectation.assess(
                index,
                env,
                mapping,
                evidence,
                Trace::new(detailed, as_of),
            )?);
        }
        let findings: Vec<_> = outcomes
            .iter()
            .filter(|o| !matches!(field(o, "status"), "satisfied" | "not-applicable"))
            .collect();
        let mut output = json!({"version":1,"environmentId":env["id"],"asOf":env["asOf"],
            "mappings":mappings.values().collect::<Vec<_>>(), "outcomes":outcomes,"findings":findings});
        if detailed {
            reconciliation::finish(&mut output, &report);
        }
        if matches!(mode, Mode::Snapshot) {
            output["environment"] = report["environment"].take();
        }
        Ok(output)
    })
}
