//! Compare two observations of an approved architecture without resolving
//! source identities, retrieving files or inferring causality.
use super::*;
use crate::snapshot::compare_snapshots;

fn valid_sources(report: &Value) -> bool {
    let inventories = list(&report["environment"]["inventories"]);
    let sources = list(&report["sources"]);
    !inventories.is_empty()
        && inventories.len() == sources.len()
        && inventories.iter().zip(sources).all(|(m, s)| {
            let w = &m["workspace"];
            w["id"].is_string()
                && w["id"] == s["workspaceId"]
                && ["sourceId", "revision", "authority"]
                    .iter()
                    .all(|k| m[k].is_string() && m[k] == s[k])
                && w["nodes"].is_array()
                && w["relations"].is_array()
                && ["nodes", "relations", "capabilities"]
                    .iter()
                    .all(|key| list(&w[key]).iter().all(|record| record["id"].is_string()))
        })
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Baseline {
    id: String,
    revision: String,
    approval_id: String,
    environment_id: String,
    rule_version: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Context {
    baseline: Baseline,
    extensions: BTreeMap<String, String>,
    #[serde(default)]
    failures: BTreeMap<String, String>,
}

/// Versioned input for [`compare_baselines`]. Includes the normalized inventories
/// and profiles. Hosts control retention and access to these artifacts.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArchitectureSnapshot {
    version: u32,
    as_of: String,
    context: Context,
    report: Option<Value>,
}

impl ArchitectureSnapshot {
    fn validate(&self) -> Result<(), EvaluationError> {
        let baseline = &self.context.baseline;
        let pins = json!(self.context);
        if self.version != 1
            || has_blank(&pins)
            || self
                .context
                .extensions
                .keys()
                .chain(self.context.failures.keys())
                .any(|s| s.trim().is_empty())
        {
            return Err(EvaluationError::invalid(
                "Expected v1 baseline and nonblank pins.",
            ));
        }
        instant(&self.as_of)?;
        match &self.report {
            None if !self.context.failures.is_empty() => Ok(()),
            Some(r)
                if self.context.failures.is_empty()
                    && r["version"] == 1
                    && r["environment"]["version"] == 1
                    && r["asOf"] == self.as_of
                    && r["environment"]["asOf"] == self.as_of
                    && r["environmentId"] == baseline.environment_id
                    && r["environment"]["id"] == baseline.environment_id
                    && r["ruleVersion"] == baseline.rule_version
                    && valid_sources(r)
                    && r["outcomes"].is_array()
                    && list(&r["outcomes"]).iter().all(|o| {
                        o["expectation"]["id"].is_string()
                            && matches!(
                                field(o, "status"),
                                "satisfied"
                                    | "violated"
                                    | "partial"
                                    | "unverified"
                                    | "waived"
                                    | "not-applicable"
                            )
                    })
                    && r["coverage"]["total"] == list(&r["outcomes"]).len()
                    && r["mappings"].is_array()
                    && r["localSnapshots"].is_array()
                    && r["environment"]["links"].is_array()
                    && r["environment"]["requirements"].is_array() =>
            {
                Ok(())
            }
            _ => Err(EvaluationError::invalid(
                "Expected matching baseline, scope and reconciliation pins or explicit retrieval failures.",
            )),
        }
    }

    fn summary(&self) -> Value {
        let mut summary = json!({"asOf":self.as_of,"context":self.context});
        if let Some(report) = &self.report {
            merge(&mut summary, &pick(report, &["coverage", "sources"]));
            let gaps: Vec<_> = list(&report["outcomes"])
                .iter()
                .filter(|o| matches!(field(o, "status"), "partial" | "unverified"))
                .map(|o| {
                    pick(
                        o,
                        &["id", "status", "category", "diagnostic", "coverageGaps"],
                    )
                })
                .collect();
            summary["gaps"] = json!(gaps);
        }
        summary
    }
}

/// Capture the same result as [`super::reconcile`] plus the ordered composition.
/// `context` pins the approved baseline and installed extension versions.
/// A failed source read supplies an environment header and explicit failures
/// instead of presenting a partial set of inventories as the current reality.
pub fn baseline_snapshot(
    input: &Value,
    plan: &Value,
    context: &Value,
) -> Result<ArchitectureSnapshot, EvaluationError> {
    let context: Context = serde_json::from_value(context.clone())
        .map_err(|e| EvaluationError::invalid(format!("Invalid snapshot context: {e}")))?;
    let env = &input["environment"];
    if env["version"] != 1 || env["id"] != context.baseline.environment_id {
        return Err(EvaluationError::invalid("Unexpected baseline environment."));
    }
    let report = if context.failures.is_empty() {
        let mut result = run(input, plan, Mode::Snapshot)?;
        if result["status"] == "invalid" {
            return Err(EvaluationError::invalid(format!(
                "Invalid composition: {}",
                result["diagnostics"]
            )));
        }
        result.sort_all_objects();
        Some(result)
    } else {
        None
    };
    let snapshot = ArchitectureSnapshot {
        version: 1,
        as_of: field(env, "asOf").to_owned(),
        context,
        report,
    };
    snapshot.validate()?;
    Ok(snapshot)
}

// Keep provenance beside each value. Advancing a workspace revision does not
// make every node in an otherwise identical inventory a changed implementation.
struct Record<'a> {
    domain: &'static str,
    reference: Value,
    value: Value,
    source: &'a Value,
}

type Records<'a> = BTreeMap<(&'static str, String), Record<'a>>;

fn records(report: &Value) -> Records<'_> {
    let mut rows = BTreeMap::new();
    let mut add = |domain, kind, reference: Value, value: Value, source| {
        rows.insert(
            (kind, reference.to_string()),
            Record {
                domain,
                reference,
                value,
                source,
            },
        );
    };
    let env = &report["environment"];
    for (member, source) in list(&env["inventories"])
        .iter()
        .zip(list(&report["sources"]))
    {
        let w = &member["workspace"];
        let id = &w["id"];
        let outcomes = list(&report["outcomes"]);
        let domain = if outcomes
            .iter()
            .any(|o| o["expectation"]["targetWorkspaceId"] == *id)
        {
            "implementation"
        } else if field(source, "authority") == "intended"
            || outcomes
                .iter()
                .any(|o| o["expectation"]["subject"]["workspaceId"] == *id)
        {
            "intent"
        } else if outcomes
            .iter()
            .any(|o| o["expectation"]["evidence"]["reference"]["workspaceId"] == *id)
        {
            "evidence"
        } else {
            "scope"
        };
        let workspace = json!({"workspaceId":id});
        add("scope", "source", workspace.clone(), source.clone(), source);
        if let Some(profile) = member.get("profile") {
            add("policy", "profile", workspace, profile.clone(), source);
        }
        for (collection, kind, key) in [
            ("nodes", "node", "nodeId"),
            ("relations", "relation", "relationId"),
            ("capabilities", "capability", "capabilityId"),
        ] {
            for item in list(&w[collection]) {
                let reference = json!({"workspaceId":id,(key):item["id"]});
                let mut value = item.clone();
                if let Some(evidence) = value.as_object_mut().and_then(|v| v.remove("evidence")) {
                    // Duplicate evidence IDs are ambiguous. Keep the entire group;
                    // a map with last-write-wins would invent a winner.
                    let mut groups = BTreeMap::<&str, Vec<&Value>>::new();
                    for entry in list(&evidence) {
                        groups.entry(field(entry, "id")).or_default().push(entry);
                    }
                    for (eid, items) in groups {
                        let mut at = reference.clone();
                        at["evidenceId"] = json!(eid);
                        add("evidence", "evidence", at, json!(items), source);
                    }
                }
                add(
                    if kind == "capability" {
                        "evidence"
                    } else {
                        domain
                    },
                    kind,
                    reference,
                    value,
                    source,
                );
            }
        }
    }
    for (domain, kind, key, items) in [
        ("mapping", "link", "linkId", &env["links"]),
        ("mapping", "mapping", "mappingId", &report["mappings"]),
        (
            "evidence",
            "requirement",
            "requirementId",
            &env["requirements"],
        ),
    ] {
        for item in list(items) {
            add(
                domain,
                kind,
                json!({(key):item["id"]}),
                item.clone(),
                &Value::Null,
            );
        }
    }
    for outcome in list(&report["outcomes"]) {
        let e = &outcome["expectation"];
        let reference = json!({"expectationId":e["id"]});
        // Pair by stable ID across revisions. Preserve the exact versioned
        // finding IDs on both sides, including waived and planned checks.
        add(
            "intent",
            "expectation",
            reference.clone(),
            pick(
                e,
                &[
                    "id",
                    "version",
                    "environmentId",
                    "subject",
                    "targetWorkspaceId",
                    "predicate",
                    "authority",
                    "approvalState",
                    "source",
                    "diagnosticRef",
                    "waiver",
                    "effectiveFrom",
                ],
            ),
            &e["source"],
        );
        add(
            "mapping",
            "selection",
            reference.clone(),
            pick(e, &["mappingId"]),
            &e["source"],
        );
        add(
            "evidence",
            "requirement-pin",
            reference.clone(),
            e["evidence"].clone(),
            &e["source"],
        );
        add(
            "evaluation",
            "outcome",
            reference,
            outcome.clone(),
            &e["source"],
        );
    }
    rows
}

// Direct, observed dependencies only. A configured extension or a proposed
// match cannot establish who consumes a changed implementation.
#[derive(Default, Serialize)]
struct Impact {
    expectations: Vec<Value>,
    consumers: Vec<Value>,
}

type Impacts<'a> = BTreeMap<(&'a str, &'a str), Impact>;

fn impacts(report: &Value) -> Impacts<'_> {
    let mut index = Impacts::new();
    for outcome in list(&report["outcomes"]) {
        let e = &outcome["expectation"];
        let mut seen = BTreeSet::new();
        for at in [
            &outcome["implementation"],
            &e["subject"],
            &e["predicate"]["target"],
        ] {
            let key = (field(at, "workspaceId"), field(at, "nodeId"));
            if !key.1.is_empty() && seen.insert(key) {
                index.entry(key).or_default().expectations.push(json!({
                    "id":outcome["id"], "subject":e["subject"], "source":e["source"]
                }));
            }
        }
    }
    for member in list(&report["environment"]["inventories"])
        .iter()
        .filter(|m| observed(m))
    {
        let w = &member["workspace"];
        for edge in list(&w["relations"]) {
            if edge["kind"] == "dependency" && (edge.get("authority").is_none() || observed(edge)) {
                let key = (field(w, "id"), field(edge, "targetNodeId"));
                index.entry(key).or_default().consumers.push(json!({
                    "workspaceId":w["id"],"nodeId":edge["sourceNodeId"],"relationId":edge["id"],
                    "sourceId":member["sourceId"],"revision":member["revision"]
                }));
            }
        }
    }
    index
}

fn side(impact: &Impacts, kind: &str, record: Option<&Record>) -> Value {
    let Some(record) = record else {
        return Value::Null;
    };
    let mut detail = json!({"value":record.value});
    if !record.source.is_null() {
        detail["source"] = record.source.clone();
    }
    if matches!(kind, "relation" | "node") {
        let node = if kind == "relation" {
            field(&record.value, "sourceNodeId")
        } else {
            field(&record.reference, "nodeId")
        };
        let key = (field(&record.reference, "workspaceId"), node);
        detail["impact"] = json!(impact.get(&key).unwrap_or(&Impact::default()));
    }
    detail
}

// An absent observation behind an unavailable capability is not a removal.
fn unavailable(report: &Value, at: &Value) -> bool {
    list(&report["outcomes"]).iter().any(|o| {
        let evidence = &o["expectation"]["evidence"];
        let reference = &evidence["reference"];
        o["category"] == "unavailable"
            && evidence["evidenceId"] == at["evidenceId"]
            && reference["workspaceId"] == at["workspaceId"]
            && reference["nodeId"] == at["nodeId"]
            && reference["relationId"] == at["relationId"]
    })
}

fn compare_records(before: &Value, after: &Value, changes: &mut Vec<Value>) {
    let left = records(before);
    let right = records(after);
    let previous_impact = impacts(before);
    let current_impact = impacts(after);
    for key in left.keys().chain(right.keys()).collect::<BTreeSet<_>>() {
        let (kind, _) = key;
        let old = left.get(key);
        let new = right.get(key);
        let record = new.or(old).unwrap();
        let change = match (old, new) {
            (Some(b), Some(c)) if b.value == c.value => continue,
            (None, _) if *kind == "evidence" && unavailable(before, &record.reference) => "unknown",
            (_, None) if *kind == "evidence" && unavailable(after, &record.reference) => "unknown",
            (None, _) => "added",
            (_, None) => "removed",
            _ => "changed",
        };
        let mut delta = json!({"domain":record.domain,"kind":kind,"reference":record.reference,
            "change":change,"before":side(&previous_impact,kind,old),"after":side(&current_impact,kind,new)});
        if *kind == "outcome" {
            let from = &delta["before"]["value"];
            let to = &delta["after"]["value"];
            let transition = match (field(from, "category"), field(to, "category")) {
                (_, "planned-transition") => "planned",
                ("planned-transition", _)
                    if from["expectation"]["effectiveFrom"]
                        == to["expectation"]["effectiveFrom"]
                        && to["status"] != "not-applicable"
                        && to["coverage"]["intent"] == "verified" =>
                {
                    "effective"
                }
                _ if from["status"] == "satisfied"
                    && matches!(field(to, "status"), "partial" | "unverified") =>
                {
                    "lost-verification"
                }
                _ if to["baseStatus"] == "violated"
                    && from["status"] == "satisfied"
                    && from["implementation"] == to["implementation"]
                    && from["expectation"]["predicate"] == to["expectation"]["predicate"]
                    && to["category"] == "forbidden-dependency" =>
                {
                    "unexpected-dependency"
                }
                _ => "outcome",
            };
            delta["transition"] = json!(transition);
        }
        changes.push(delta);
    }
}

// Existing metric comparison assumes comparable numeric populations. Never
// substitute zero for a missing profile, missing metric or failed retrieval.
fn local_deltas(before: &Value, after: &Value) -> Vec<Value> {
    let mut deltas = Vec::new();
    let profile = |report: &Value, id: &Value| {
        list(&report["environment"]["inventories"])
            .iter()
            .find(|m| m["workspace"]["id"] == *id)
            .map(|m| m["profile"].clone())
    };
    for b in list(&before["localSnapshots"]) {
        let id = &b["workspaceId"];
        let Some(c) = list(&after["localSnapshots"])
            .iter()
            .find(|c| c["workspaceId"] == *id)
        else {
            continue;
        };
        if b["sourceId"] != c["sourceId"] || profile(before, id) != profile(after, id) {
            continue;
        }
        let fields = [
            "metrics",
            "scores",
            "violations",
            "health",
            "signalBreakdown",
            "metricBreakdown",
            "topIssues",
        ];
        if pick(b, &fields) == pick(c, &fields) {
            continue;
        }
        let compatible = ["metrics", "scores"].iter().all(|key| {
            let Some(left) = b[key].as_object() else {
                return false;
            };
            let Some(right) = c[key].as_object() else {
                return false;
            };
            left.keys().eq(right.keys())
                && left.values().chain(right.values()).all(Value::is_number)
        });
        let delta = if compatible {
            compare_snapshots(b, c)
        } else {
            Value::Null
        };
        deltas.push(json!({"workspaceId":id,"comparison":delta}));
    }
    deltas
}

/// Compare trusted snapshots of the same environment in chronological order.
/// An incomplete comparison may still contain independently observed changes.
/// Only the host can decide which approved baseline artifacts to supply.
pub fn compare_baselines(
    before: &ArchitectureSnapshot,
    after: &ArchitectureSnapshot,
) -> Result<Value, EvaluationError> {
    before.validate()?;
    after.validate()?;
    let b = &before.context.baseline;
    let c = &after.context.baseline;
    if b.environment_id != c.environment_id || instant(&before.as_of)? > instant(&after.as_of)? {
        return Err(EvaluationError::invalid(
            "Expected the same environment in chronological order.",
        ));
    }
    let mut output = json!({"version":1,"baseline":before.summary(),"current":after.summary(),
        "status":"incomplete","changes":[],"localComparisons":[]});
    let (Some(left), Some(right)) = (&before.report, &after.report) else {
        return Ok(output);
    };
    let mut changes = Vec::new();
    for (domain, kind, old, new) in [
        (
            "intent",
            "baseline",
            pick(&json!(b), &["id", "revision", "approvalId"]),
            pick(&json!(c), &["id", "revision", "approvalId"]),
        ),
        (
            "policy",
            "rules",
            json!(b.rule_version),
            json!(c.rule_version),
        ),
        (
            "policy",
            "extensions",
            json!(before.context.extensions),
            json!(after.context.extensions),
        ),
    ] {
        if old != new {
            changes.push(
                json!({"domain":domain,"kind":kind,"reference":{"environmentId":b.environment_id},
                "change":"changed","before":{"value":old},"after":{"value":new}}),
            );
        }
    }
    compare_records(left, right, &mut changes);
    let locals = local_deltas(left, right);
    let incomplete = ["baseline", "current"]
        .iter()
        .any(|key| !list(&output[key]["gaps"]).is_empty() || output[key]["coverage"]["total"] == 0)
        || locals.iter().any(|d| d["comparison"].is_null());
    output["status"] = json!(if incomplete {
        "incomplete"
    } else if changes.is_empty() && locals.is_empty() {
        "unchanged"
    } else {
        "changed"
    });
    output["changes"] = Value::Array(changes);
    output["localComparisons"] = Value::Array(locals);
    output.sort_all_objects();
    Ok(output)
}
