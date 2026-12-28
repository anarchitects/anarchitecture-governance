import { types } from 'node:util';
import * as js from '../dist/index.js';
import {
  assembleAssessment,
  combineSignals,
  normalizeCreatedAt,
} from '../dist/assessment-runtime.js';
import {
  binding,
  dataRecord,
  dataRecords,
  invoke,
  portable,
} from './native.mjs';

// Restore borrowed values after hashing and selection. Equal metadata and
// duplicate IDs can belong to distinct records, so use the source position.
export function restoreSignals(indexed, findings, violations) {
  return indexed.map(([index, signal]) => {
    const original =
      signal.source === 'conformance'
        ? findings[index].metadata
        : signal.source === 'policy'
          ? violations[index].details
          : null;
    if (original && signal.metadata) {
      for (const [key, value] of Object.entries(signal.metadata)) {
        if (value !== null && typeof value === 'object')
          signal.metadata[key] = original[key];
      }
    }
    return signal;
  });
}

// Check shapes only after the descriptor scan so getters are never replayed.
function records(values) {
  return (
    Array.isArray(values) &&
    values.every(
      (value) =>
        value !== null && typeof value === 'object' && !Array.isArray(value),
    )
  );
}

function validSignals(signals) {
  return (
    records(signals) &&
    signals.every(
      (s) =>
        typeof s.type === 'string' &&
        typeof s.source === 'string' &&
        typeof s.severity === 'string',
    )
  );
}

function validMeasurements(measurements) {
  return (
    records(measurements) &&
    measurements.every(
      (m) =>
        typeof m.id === 'string' &&
        typeof m.name === 'string' &&
        typeof m.score === 'number',
    )
  );
}

export function validFindings(findings) {
  return (
    records(findings) &&
    findings.every(
      (f) =>
        Array.isArray(f.relatedNodeIds) && Array.isArray(f.relatedRelationIds),
    )
  );
}

export function validSnapshot(snapshot) {
  return (
    records(snapshot?.nodes) &&
    snapshot.nodes.every((node) => typeof node.id === 'string') &&
    records(snapshot.relations) &&
    snapshot.relations.every(
      (r) =>
        typeof r.sourceNodeId === 'string' &&
        typeof r.targetNodeId === 'string',
    )
  );
}

// Date.parse accepts additional timestamp forms in Node. Canonicalize before
// Rust derives the signal identity, keeping the caller's snapshot untouched.
export function wireSnapshot(snapshot) {
  return { ...snapshot, extractedAt: normalizeCreatedAt(snapshot.extractedAt) };
}

export function buildGovernanceGraphSignals(snapshot, options = {}) {
  const data = { snapshot, options };
  if (!portable(data) || !options || !validSnapshot(snapshot))
    return js.buildGovernanceGraphSignals(snapshot, options);
  return invoke(binding.graphSignals, {
    snapshot: wireSnapshot(snapshot),
    options,
  });
}

export function buildGovernanceConformanceSignals(snapshot) {
  if (!portable(snapshot) || !validFindings(snapshot?.findings))
    return js.buildGovernanceConformanceSignals(snapshot);
  return restoreSignals(
    invoke(binding.conformanceSignals, wireSnapshot(snapshot)),
    snapshot.findings,
  );
}

export function buildGovernancePolicySignals(violations, options = {}) {
  if (
    !portable(violations) ||
    !records(violations) ||
    violations.some(({ reference }) =>
      [reference?.relatedNodeIds, reference?.relatedRelationIds].some(
        (ids) => ids != null && !Array.isArray(ids),
      ),
    ) ||
    !portable(options) ||
    !options
  )
    return js.buildGovernancePolicySignals(violations, options);
  const createdAt = normalizeCreatedAt(
    options.createdAt ?? new Date().toISOString(),
  );
  return restoreSignals(
    invoke(binding.policySignals, { violations, createdAt }),
    [],
    violations,
  );
}

export function mergeGovernanceSignals(...groups) {
  if (!groups.every(dataRecords)) return js.mergeGovernanceSignals(...groups);
  const signals = groups.flat();
  // Metadata is neither a key nor a sort input. Borrow it from the winner.
  const wire = signals.map(({ metadata: _metadata, ...signal }) => signal);
  if (!portable(wire)) return js.mergeGovernanceSignals(...groups);
  return invoke(binding.mergeAssessmentSignals, { signals: wire }).map(
    (index) => signals[index],
  );
}

export function buildGovernanceSignals(options) {
  return combineSignals(options, {
    buildGovernanceGraphSignals,
    buildGovernanceConformanceSignals,
    buildGovernancePolicySignals,
    mergeGovernanceSignals,
  });
}

function select(recordsToFilter, reportType, metric, fallback) {
  // The unfiltered API returns the array itself.
  if (
    !['architecture', 'boundaries', 'ownership'].includes(reportType) ||
    !dataRecords(recordsToFilter)
  )
    return fallback(recordsToFilter, reportType);
  const key = metric ? 'family' : 'category';
  const fields = recordsToFilter.map((record) =>
    Object.hasOwn(record, key) ? { [key]: record[key] } : {},
  );
  if (!portable(fields)) return fallback(recordsToFilter, reportType);
  const indices = invoke(binding.reportIndices, {
    records: fields,
    reportType,
    metric,
  });
  return indices.map((index) => recordsToFilter[index]);
}

export function filterViolationsForReportType(violations, reportType) {
  return select(
    violations,
    reportType,
    false,
    js.filterViolationsForReportType,
  );
}

export function filterSignalsForReportType(signals, reportType) {
  return select(signals, reportType, false, js.filterSignalsForReportType);
}

export function filterMeasurementsForReportType(measurements, reportType) {
  return select(
    measurements,
    reportType,
    true,
    js.filterMeasurementsForReportType,
  );
}

function topGroups(signals, issuesOnly, fallback) {
  if (!portable(signals) || !validSignals(signals)) return fallback(signals);
  // Direct callers observe both optional keys even when they are undefined.
  return invoke(binding.topGroups, { signals, issuesOnly }).map(
    ({
      type,
      source,
      severity,
      count,
      subjects,
      ruleId,
      message,
      sourcePluginId,
    }) => ({
      type,
      source,
      severity,
      count,
      subjects,
      ruleId,
      message,
      sourcePluginId,
    }),
  );
}

export function buildTopIssues(signals) {
  return topGroups(signals, true, js.buildTopIssues);
}

export function buildTopSignals(signals) {
  return topGroups(signals, false, js.buildTopSignals);
}

export function buildSignalBreakdown(signals) {
  if (!portable(signals) || !validSignals(signals))
    return js.buildSignalBreakdown(signals);
  return invoke(binding.signalBreakdown, { signals });
}

export function buildMetricBreakdown(measurements) {
  if (
    !portable(measurements) ||
    !validMeasurements(measurements) ||
    measurements.some((m) => typeof m.family !== 'string')
  )
    return js.buildMetricBreakdown(measurements);
  return invoke(binding.metricBreakdown, { measurements });
}

export function buildGovernanceAssessment(input) {
  return assembleAssessment(input, {
    filterViolationsForReportType,
    filterSignalsForReportType,
    filterMeasurementsForReportType,
    buildSignalBreakdown,
    buildMetricBreakdown,
    buildTopIssues,
    buildTopSignals,
  });
}

export function buildGovernanceRecommendations(violations, measurements) {
  const data = { violations, measurements };
  if (!portable(data) || !records(violations) || !records(measurements))
    return js.buildGovernanceRecommendations(violations, measurements);
  return invoke(binding.recommendations, data);
}

// Top groups can have undefined optional properties. Inspect only the data
// needed for health, without invoking array accessors or cloning issue records.
function projectIssues(issues) {
  if (
    types.isProxy(issues) ||
    !Array.isArray(issues) ||
    Object.getPrototypeOf(issues) !== Array.prototype
  )
    return;
  const projected = [];
  for (let index = 0; index < issues.length; index++) {
    const issue = Object.getOwnPropertyDescriptor(issues, index)?.value;
    if (!dataRecord(issue)) return;
    const { type, subjects, count } = issue;
    if (!Array.isArray(subjects) || !Number.isSafeInteger(count) || count < 0)
      return;
    projected.push({ type, subjects, count });
  }
  return projected;
}

export function calculateGovernanceHealth(
  measurements,
  weights = {},
  thresholds = {},
  explain = {},
) {
  const fallback = () =>
    js.calculateGovernanceHealth(measurements, weights, thresholds, explain);
  if (!dataRecord(explain) || !weights || !thresholds) return fallback();
  const issues = explain.topIssues ?? [];
  const data = {
    measurements,
    weights,
    thresholds,
    explain: { ...explain, topIssues: projectIssues(issues) },
  };
  if (
    !portable(data) ||
    !validMeasurements(measurements) ||
    (explain.subjectHotspotLimit != null &&
      !Number.isSafeInteger(explain.subjectHotspotLimit))
  )
    return fallback();
  const {
    score,
    status,
    grade,
    hotspots,
    metricHotspots,
    subjectHotspots,
    explainability,
  } = invoke(binding.calculateHealth, data);
  explainability.dominantIssues = explainability.dominantIssues.map(
    (_, i) => issues[i],
  );
  return {
    score,
    status,
    grade,
    hotspots,
    metricHotspots,
    subjectHotspots,
    explainability,
  };
}
