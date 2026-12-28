//! Precedence is mandatory. Weights only distinguish ready proposals with
//! known weights. Stable ID order inside a batch is for display.
use super::*;

type Graph<'a> = BTreeMap<&'a str, BTreeSet<&'a str>>;

fn reachable<'a>(start: &'a str, graph: &Graph<'a>) -> BTreeSet<&'a str> {
    let mut pending = vec![start];
    let mut seen = BTreeSet::new();
    while let Some(id) = pending.pop() {
        if seen.insert(id) {
            pending.extend(graph[&id].iter().copied());
        }
    }
    seen
}

fn explain_blocked(pending: &Graph, diagnostics: &mut Vec<Value>) {
    // Only mutual reachability establishes a cycle. Downstream work may be
    // blocked by one without participating in it.
    let mut reverse: Graph = pending.keys().map(|&id| (id, BTreeSet::new())).collect();
    for (&id, needs) in pending {
        for &need in needs {
            reverse.get_mut(need).unwrap().insert(id);
        }
    }
    let mut reported = BTreeSet::new();
    for (&id, needs) in pending {
        if reported.contains(id) {
            continue;
        }
        let dependencies = reachable(id, pending);
        let consumers = reachable(id, &reverse);
        let component: Vec<_> = dependencies.intersection(&consumers).copied().collect();
        if component.len() > 1 || needs.contains(id) {
            reported.extend(component.iter().copied());
            diagnostics.push(json!({"code":"cycle","proposalIds":component}));
        } else {
            diagnostics.push(json!({"code":"blocked-by-cycle","proposalId":id,"requires":needs}));
        }
    }
}

pub(super) fn schedule(proposals: &BTreeMap<String, Proposal>) -> (Vec<Value>, Vec<Value>) {
    let mut pending: Graph = proposals
        .values()
        .map(|p| {
            (
                p.id.as_str(),
                p.requires.iter().map(String::as_str).collect(),
            )
        })
        .collect();
    let mut dependents = Graph::new();
    let mut ready = BTreeMap::<Option<u32>, BTreeSet<&str>>::new();
    for (&id, needs) in &pending {
        if needs.is_empty() {
            ready.entry(proposals[id].weight).or_default().insert(id);
        }
        for &need in needs {
            dependents.entry(need).or_default().insert(id);
        }
    }
    let mut steps = Vec::new();
    let mut diagnostics = Vec::new();
    while let Some((weight, mut batch)) = ready.pop_last() {
        // Unweighted work is incomparable with the highest known weight.
        let unweighted = ready.remove(&None);
        let missing = weight.is_none() || unweighted.is_some();
        if let Some(other) = unweighted {
            batch.extend(other);
        }
        if batch.len() > 1 {
            diagnostics.push(json!({"code":"ambiguous-order","proposalIds":batch,
                "reason":if missing {"missing-weight"} else {"equal-weight"}}));
        }
        let checks: Vec<_> = batch
            .iter()
            .flat_map(|id| &proposals[*id].finding_ids)
            .collect();
        steps.push(json!({"kind":"review","proposalIds":batch}));
        steps.push(json!({"kind":"verify","findingIds":checks,
            "instruction":"Collect fresh evidence and reconcile the referenced expectations against the approved decision and mappings."}));
        for id in batch {
            pending.remove(id);
            for &next in dependents.get(id).into_iter().flatten() {
                let needs = pending.get_mut(next).unwrap();
                needs.remove(id);
                if needs.is_empty() {
                    ready
                        .entry(proposals[next].weight)
                        .or_default()
                        .insert(next);
                }
            }
        }
    }
    if !pending.is_empty() {
        explain_blocked(&pending, &mut diagnostics);
    }
    (steps, diagnostics)
}
