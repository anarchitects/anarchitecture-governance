//! Evidence captured while applying the v1 predicates. A later check cannot
//! manufacture coverage for an earlier check that failed or was skipped.
use super::*;
use crate::snapshot::metric_snapshot;

pub(super) fn outcome_id(environment: &str, expectation: &str, version: &str) -> String {
    json!([environment, expectation, version]).to_string()
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Stage {
    Scope,
    Planned,
    Intent,
    Mapping,
    Capability,
    Evidence,
    Complete,
}

pub(super) struct Trace {
    pub detailed: bool,
    pub as_of: DateTime<chrono::FixedOffset>,
    pub stage: Stage,
    pub observation: Value,
    relations: Vec<Value>,
}

impl Trace {
    pub fn new(detailed: bool, as_of: DateTime<chrono::FixedOffset>) -> Self {
        Self {
            detailed,
            as_of,
            stage: Stage::Scope,
            observation: Value::Null,
            relations: Vec::new(),
        }
    }

    pub fn matching_edges<'a>(
        &mut self,
        workspace: &Value,
        mut edges: impl Iterator<Item = &'a Value>,
    ) -> Check<bool> {
        if !self.detailed {
            return Ok(edges.next().is_some());
        }
        let mut proposed_edge = false;
        for edge in edges {
            if edge.get("authority").is_some() && !observed(edge) {
                proposed_edge = true;
                continue;
            }
            self.relations
                .push(json!({"workspaceId":workspace["id"],"relationId":edge["id"]}));
        }
        self.relations
            .sort_by(|a, b| field(a, "relationId").cmp(field(b, "relationId")));
        if proposed_edge && self.relations.is_empty() {
            return Err("unobserved-relation");
        }
        Ok(!self.relations.is_empty())
    }

    fn coverage(&self, stage: Stage) -> &'static str {
        match self.stage.cmp(&stage) {
            std::cmp::Ordering::Less => "not-checked",
            std::cmp::Ordering::Equal => "unverified",
            std::cmp::Ordering::Greater => "verified",
        }
    }

    fn gap(&self, expectation: &Expectation, outcome: &Value) -> (&'static str, &'static str) {
        let diagnostic = field(outcome, "diagnostic");
        let gaps = &outcome["coverageGaps"];
        match field(outcome, "baseStatus") {
            "satisfied" => ("satisfied", ""),
            "not-applicable" if self.stage == Stage::Planned => ("planned-transition", ""),
            "not-applicable" => ("outside-environment", ""),
            "violated" => match expectation.predicate {
                Predicate::RequiredRealization {} => (
                    "missing-realization",
                    "Check the absent implementation against the approved realization.",
                ),
                Predicate::ForbiddenDependency { .. } => (
                    "forbidden-dependency",
                    "Review the observed dependency against the approved boundary.",
                ),
                Predicate::RequiredInterface { .. } => (
                    "missing-interface",
                    "Check the required interface against the exposed interfaces.",
                ),
                Predicate::RequiredEvidence { .. } => {
                    ("failed-evidence", "Inspect the failing evidence report.")
                }
            },
            "partial" => (
                "partial-evidence",
                "Inspect the incomplete parts of the reported result.",
            ),
            _ => match diagnostic {
                "unapproved-expectation" | "unapproved-intent" => (
                    "unapproved-intent",
                    "Confirm the authority and approval for this intent revision.",
                ),
                "wrong-intent-revision" => (
                    "intent-mismatch",
                    "Check the pinned intent source and revision.",
                ),
                _ if self.stage == Stage::Intent => {
                    ("missing-intent", "Supply the referenced intent record.")
                }
                _ if self.stage == Stage::Mapping => (
                    "traceability-gap",
                    "Resolve the qualified mapping and its review diagnostics.",
                ),
                "missing-requirement"
                | "wrong-requirement"
                | "wrong-evidence-source"
                | "wrong-evidence-scope" => (
                    "evidence-mismatch",
                    "Check the evidence requirement, producer and subject pins.",
                ),
                "stale-evidence" | "stale-capability" => (
                    "stale-evidence",
                    "Collect evidence for the pinned revision and freshness window.",
                ),
                "unsupported-capability" | "unsupported-evidence" => (
                    "unsupported",
                    "Select an adapter that supports this observation.",
                ),
                "inaccessible-capability"
                | "unavailable-capability"
                | "inaccessible-evidence"
                | "retrieval-error" => (
                    "unavailable",
                    "Check access and adapter retrieval diagnostics.",
                ),
                "unknown-freshness" | "unknown-presence" | "unknown-conclusion"
                | "unknown-evidence" => (
                    "unknown",
                    "Obtain the missing observation details from the producer.",
                ),
                "coverage-gap"
                    if strings(gaps)
                        .any(|g| matches!(g, "missing-capability" | "version-mismatch")) =>
                {
                    (
                        "unsupported",
                        "Supply the required capability at its exact version.",
                    )
                }
                "coverage-gap" if strings(gaps).any(|g| g == "missing-evidence") => {
                    ("missing-evidence", "Supply the referenced evidence record.")
                }
                _ => (
                    "inconclusive",
                    "Resolve the observation limits before deciding conformance.",
                ),
            },
        }
    }

    pub fn explain(
        self,
        outcome: &mut Value,
        expectation: &Expectation,
        env: &Value,
        mapping: &Value,
    ) {
        let (category, hint) = self.gap(expectation, outcome);
        outcome["id"] = Value::String(outcome_id(
            field(env, "id"),
            &expectation.id,
            &expectation.version,
        ));
        outcome["category"] = json!(category);
        outcome["hint"] = if outcome["status"] == "waived" {
            json!("Review the waiver and its expiry before acting on the underlying gap.")
        } else if hint.is_empty() {
            Value::Null
        } else {
            json!(hint)
        };
        outcome["coverage"] = json!({
            "intent":self.coverage(Stage::Intent), "mapping":self.coverage(Stage::Mapping),
            "capability":self.coverage(Stage::Capability),"verification":self.coverage(Stage::Evidence)
        });
        if self.stage <= Stage::Mapping {
            outcome["implementation"] = Value::Null;
            outcome["linkId"] = Value::Null;
        }
        if self.stage < Stage::Capability {
            outcome["coverageGaps"] = json!([]);
        }
        if self.stage == Stage::Mapping {
            outcome["mappingDiagnostics"] = mapping["diagnostics"].clone();
        }
        outcome["observation"] = self.observation;
        outcome["relations"] = Value::Array(self.relations);
    }
}

fn counts<'a>(values: impl Iterator<Item = &'a str>) -> BTreeMap<&'a str, usize> {
    let mut result = BTreeMap::new();
    for value in values {
        *result.entry(value).or_insert(0) += 1;
    }
    result
}

pub(super) fn finish(output: &mut Value, composition: &Value) {
    let env = &composition["environment"];
    let outcomes = list(&output["outcomes"]);
    let mut coverage = json!({
        "total":outcomes.len(),
        "outcomes":counts(outcomes.iter().map(|o| field(o,"status"))),
        "requiredRealizations":counts(outcomes.iter()
            .filter(|o| o["expectation"]["predicate"]["kind"] == "required-realization")
            .map(|o| field(o,"baseStatus")))
    });
    for dimension in ["intent", "mapping", "capability", "verification"] {
        coverage[dimension] = json!(counts(
            outcomes.iter().map(|o| field(&o["coverage"], dimension))
        ));
    }
    let sources: Vec<_> = list(&env["inventories"])
        .iter()
        .map(|i| {
            let mut source = pick(i, &["sourceId", "revision", "authority"]);
            source["workspaceId"] = i["workspace"]["id"].clone();
            source
        })
        .collect();
    let snapshots: Vec<_> = list(&composition["assessments"])
        .iter()
        .map(|local| {
            let mut metadata = json!({"environmentId":env["id"],"asOf":env["asOf"]});
            if let Some(source) = sources
                .iter()
                .find(|s| s["workspaceId"] == local["workspaceId"])
            {
                merge(&mut metadata, source);
            }
            metric_snapshot(&local["assessment"], &metadata)
        })
        .collect();
    output["ruleVersion"] = json!("1");
    output["coverage"] = coverage;
    output["sources"] = Value::Array(sources);
    output["localSnapshots"] = Value::Array(snapshots);
}
