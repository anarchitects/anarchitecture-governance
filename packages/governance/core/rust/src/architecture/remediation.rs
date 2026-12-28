//! Advisory proposals derived from one complete v1 reconciliation. No discovery,
//! work creation, changes to observations, or decisions on behalf of reviewers.
mod ordering;

use super::*;

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Annotation {
    reference: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    owner: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    impact: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    weight: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    architecture_review: Option<String>,
}

#[derive(Deserialize, Serialize, Ord, PartialOrd, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
struct Constraint {
    before: String,
    after: String,
    reason: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Context {
    version: u32,
    #[serde(default)]
    annotations: BTreeMap<String, Annotation>,
    #[serde(default)]
    constraints: BTreeSet<Constraint>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Proposal {
    id: String,
    finding_ids: Vec<String>,
    intervention: &'static str,
    suggestion: &'static str,
    hypothesis: Option<Value>,
    unknowns: Vec<&'static str>,
    owner: Option<String>,
    impact: BTreeSet<String>,
    weight: Option<u32>,
    requires: BTreeSet<String>,
}

fn invalid() -> EvaluationError {
    EvaluationError::invalid(
        "Expected a complete v1 architecture reconciliation with consistent findings.",
    )
}

// A focused CLI view, assessment without coverage, or truncated export cannot
// establish which findings are missing. Check membership before grouping.
fn findings(report: &Value) -> Result<BTreeMap<&str, &Value>, EvaluationError> {
    let outcomes = report["outcomes"].as_array().ok_or_else(invalid)?;
    if report["version"] != 1
        || report["ruleVersion"] != "1"
        || field(report, "environmentId").trim().is_empty()
        || list(&report["sources"]).is_empty()
        || !report["mappings"].is_array()
        || report["coverage"]["total"] != outcomes.len()
        || report.get("focus").is_some()
    {
        return Err(invalid());
    }
    instant(field(report, "asOf"))?;
    let mut ids = BTreeSet::new();
    let mut findings = BTreeMap::new();
    for outcome in outcomes {
        let e = &outcome["expectation"];
        let id = field(outcome, "id");
        if !ids.insert(field(e, "id"))
            || field(e, "id").is_empty()
            || field(e, "version").is_empty()
            || id
                != reconciliation::outcome_id(
                    field(report, "environmentId"),
                    field(e, "id"),
                    field(e, "version"),
                )
            || !outcome["coverage"]["verification"].is_string()
            || !outcome["category"].is_string()
            || (outcome["status"] == "violated"
                && (outcome["coverage"]["verification"] != "verified"
                    || outcome["baseStatus"] != "violated"
                    || !outcome["observation"].is_object()))
        {
            return Err(invalid());
        }
        match field(outcome, "status") {
            "satisfied" | "not-applicable" => {}
            "violated" | "unverified" | "partial" | "waived" => {
                findings.insert(id, outcome);
            }
            _ => return Err(invalid()),
        }
    }
    let mut remaining = findings.clone();
    for item in report["findings"].as_array().ok_or_else(invalid)? {
        if remaining.remove(field(item, "id")) != Some(item) {
            return Err(invalid());
        }
    }
    if !remaining.is_empty() {
        return Err(invalid());
    }
    Ok(findings)
}

// An exact relation, including the implementation source revision, is the
// only automatic cross-finding join. Equal labels, hints, or targets are not.
fn group_key(
    report: &Value,
    finding: &Value,
    note: Option<&Annotation>,
) -> Result<String, EvaluationError> {
    let single = || json!(["finding", finding["id"]]).to_string();
    if finding["status"] != "violated"
        || finding["category"] != "forbidden-dependency"
        || note.is_some_and(|n| n.architecture_review.is_some())
    {
        return Ok(single());
    }
    let relations = list(&finding["relations"]);
    if relations.is_empty() {
        return Err(invalid());
    }
    let workspace = &finding["implementation"]["workspaceId"];
    if !workspace.is_string()
        || relations
            .iter()
            .any(|r| r["workspaceId"] != *workspace || field(r, "relationId").is_empty())
    {
        return Err(invalid());
    }
    let [edge] = relations else {
        return Ok(single());
    };
    let source = list(&report["sources"])
        .iter()
        .find(|s| s["workspaceId"] == *workspace)
        .ok_or_else(invalid)?;
    if !observed(source)
        || field(source, "sourceId").is_empty()
        || field(source, "revision").is_empty()
        || finding["observation"]["metadata"]["revision"] != source["revision"]
    {
        return Err(invalid());
    }
    Ok(json!([
        "relation",
        report["environmentId"],
        workspace,
        source["sourceId"],
        source["revision"],
        edge["relationId"]
    ])
    .to_string())
}

fn advice(f: &Value, review: bool) -> (&'static str, &'static str, Option<&'static str>) {
    if review
        || matches!(
            field(f, "category"),
            "unapproved-intent" | "missing-intent" | "intent-mismatch"
        )
    {
        return (
            "architecture-review",
            "Check the current architecture decision and confirm the applicable expectation before changing the implementation.",
            None,
        );
    }
    if f["category"] == "traceability-gap" {
        return (
            "mapping-review",
            "Resolve the qualified mapping and its review diagnostics.",
            None,
        );
    }
    if f["status"] != "violated" {
        return (
            "evidence-collection",
            "Obtain complete, current evidence for the pinned subject and capability.",
            None,
        );
    }
    match field(f, "category") {
        "forbidden-dependency" if list(&f["relations"]).len() == 1 => (
            "implementation",
            "Review removing or redirecting the observed dependency at its source.",
            Some(
                "The direct dependency may bypass the intended boundary. Reviewing it at its source could resolve the linked findings.",
            ),
        ),
        "missing-interface" => (
            "implementation",
            "Review the missing interface at the mapped implementation.",
            None,
        ),
        "missing-realization" => (
            "implementation",
            "Review the confirmed absence against the approved realization.",
            None,
        ),
        _ => (
            "triage",
            "Inspect the reported evidence to isolate the cause before proposing a change.",
            None,
        ),
    }
}

fn proposal(id: String, members: &[&Value], context: &Context) -> Proposal {
    let notes: Vec<_> = members
        .iter()
        .filter_map(|f| context.annotations.get(field(f, "id")))
        .collect();
    let owners: BTreeSet<_> = notes.iter().filter_map(|n| n.owner.as_ref()).collect();
    let impact: BTreeSet<_> = notes
        .iter()
        .filter_map(|n| n.impact.as_ref())
        .flatten()
        .cloned()
        .collect();
    let review = notes.iter().any(|n| n.architecture_review.is_some());
    let first = members[0];
    let (intervention, suggestion, explanation) = advice(first, review);
    // Mapping confidence describes a link. It cannot score a causal hypothesis.
    let hypothesis = explanation.map(|text| {
        json!({
            "explanation":text,"confidence":null,"relation":first["relations"][0],
            "implementation":first["implementation"],
            "revision":first["observation"]["metadata"]["revision"]
        })
    });
    let mut unknowns = Vec::new();
    if hypothesis.is_none() {
        unknowns.push("cause");
    }
    let owner = match owners.len() {
        1 => owners.first().copied().cloned(),
        n => {
            unknowns.push(if n == 0 {
                "owner"
            } else {
                "conflicting-owners"
            });
            None
        }
    };
    if notes.iter().all(|note| note.impact.is_none()) {
        unknowns.push("impact");
    }
    Proposal {
        id,
        intervention,
        suggestion,
        hypothesis,
        unknowns,
        owner,
        impact,
        finding_ids: members.iter().map(|f| field(f, "id").to_owned()).collect(),
        weight: notes.iter().filter_map(|n| n.weight).max(),
        requires: BTreeSet::new(),
    }
}

/// Group observed boundary violations and recommend a partial order for human
/// review and subsequent verification. Supply an unfiltered [`super::reconcile`]
/// report and a v1 context. Annotations and constraints use exact finding IDs.
pub fn propose_remediation(report: &Value, context: &Value) -> Result<Value, EvaluationError> {
    let findings = findings(report)?;
    let input: Context = serde_json::from_value(context.clone())
        .map_err(|e| EvaluationError::invalid(format!("Invalid remediation context: {e}")))?;
    if input.version != 1 || has_blank(context) {
        return Err(EvaluationError::invalid(
            "Expected v1 context with nonblank references.",
        ));
    }
    let mut groups = BTreeMap::<String, Vec<&Value>>::new();
    let mut assignment = BTreeMap::new();
    for (&id, &finding) in &findings {
        if finding["status"] == "waived" {
            continue;
        }
        let key = group_key(report, finding, input.annotations.get(id))?;
        assignment.insert(id, key.clone());
        groups.entry(key).or_default().push(finding);
    }
    let resolve = |id: &str| {
        assignment.get(id).ok_or_else(|| {
            EvaluationError::invalid(format!("Unknown or waived remediation finding: {id}"))
        })
    };
    for id in input.annotations.keys() {
        resolve(id)?;
    }
    let mut proposals: BTreeMap<_, _> = groups
        .into_iter()
        .map(|(id, group)| (id.clone(), proposal(id, &group, &input)))
        .collect();
    for edge in &input.constraints {
        let before = resolve(&edge.before)?;
        let after = resolve(&edge.after)?;
        proposals
            .get_mut(after)
            .unwrap()
            .requires
            .insert(before.clone());
    }
    let (steps, diagnostics) = ordering::schedule(&proposals);
    let mut sources = list(&report["sources"]).to_vec();
    sources.sort_by(|a, b| field(a, "workspaceId").cmp(field(b, "workspaceId")));
    let mut mappings = list(&report["mappings"]).to_vec();
    mappings.sort_by(|a, b| field(a, "id").cmp(field(b, "id")));
    let mut output = json!({
        "version":1,"mode":"advisory","environmentId":report["environmentId"],"asOf":report["asOf"],
        "ruleVersion":report["ruleVersion"],"coverage":report["coverage"],
        "sources":sources,"mappings":mappings,"findings":findings.values().collect::<Vec<_>>(),
        "annotations":input.annotations,"constraints":input.constraints,
        "proposals":proposals.into_values().collect::<Vec<_>>(),"steps":steps,"diagnostics":diagnostics
    });
    output.sort_all_objects();
    Ok(output)
}
