import assert from 'node:assert/strict';
import { cases } from './replay.ts';
import { traceDispatch } from './trace-dispatch.mjs';

const operations = [
  'graphSignals',
  'conformanceSignals',
  'policySignals',
  'assessmentSignals',
  'mergeAssessmentSignals',
  'assessmentMeasurements',
  'topGroups',
  'signalBreakdown',
  'metricBreakdown',
  'calculateHealth',
  'recommendations',
  'reportIndices',
  'finishAssessment',
];

export function verifySignalsAndReports(reference, core, binding) {
  return traceDispatch(binding, operations, (dispatched) =>
    compare(reference, core, dispatched),
  );
}

async function compare(reference, core, dispatched) {
  const [workspace, profile] = cases.find(
    (c) => c.id === 'built-in-policy-findings',
  ).args;
  const [graphSnapshot] = cases.find(
    (c) => c.id === 'graph-conflict-and-missing-endpoint',
  ).args;
  const createdAt = graphSnapshot.extractedAt;
  const [sample] = cases.find((c) => c.id === 'conformance-invalid-time')
    .args[0].findings;
  const finding = (nodeId) => ({
    ...sample,
    nodeId,
    metadata: { nested: { evidence: ['file'] } },
  });
  const findings = [finding('z'), finding('a'), finding('a')];
  const conformanceSnapshot = { extractedAt: createdAt, findings };
  const direct = (name, ...args) => {
    const result = core[name](...args);
    assert.deepEqual(result, reference[name](...args), name);
    return result;
  };
  direct('buildGovernanceGraphSignals', {
    ...graphSnapshot,
    extractedAt: '2025-02-01T10:00Z',
  });
  dispatched('graphSignals');
  const derived = direct(
    'buildGovernanceConformanceSignals',
    conformanceSnapshot,
  );
  dispatched('conformanceSignals');
  assert.equal(derived[0].metadata.nested, findings[1].metadata.nested);
  assert.equal(derived[1].metadata.nested, findings[2].metadata.nested);
  const original = reference.evaluateGovernancePolicies(workspace, profile);
  const details = { evidence: [{ source: 'example' }] };
  const policy = direct(
    'buildGovernancePolicySignals',
    [
      { ruleId: 'extension' },
      { ...original[0], details },
      { ...original[0], details: structuredClone(details) },
    ],
    { createdAt },
  );
  dispatched('policySignals');
  assert.equal(policy[0].metadata.evidence, details.evidence);
  assert.notEqual(policy[1].metadata.evidence, details.evidence);
  const merged = direct('mergeGovernanceSignals', policy, derived);
  dispatched('mergeAssessmentSignals');
  assert.ok(merged.includes(policy[0]) && !merged.includes(policy[1]));
  const combined = direct('buildGovernanceSignals', {
    graphSnapshot,
    conformanceSnapshot,
    policyViolations: original,
    graphSignalOptions: {
      allowedDomainDependencies: profile.allowedDomainDependencies,
    },
  });
  dispatched(
    'graphSignals',
    'conformanceSignals',
    'policySignals',
    'mergeAssessmentSignals',
  );

  const input = {
    workspace,
    profile,
    graphSnapshot,
    conformanceFindings: findings,
    warnings: ['second', 'first'],
  };
  const result = await core.buildGovernanceAssessmentArtifacts({
    ...input,
    includeTopSignals: true,
  });
  dispatched(
    'assessmentSignals',
    'mergeAssessmentSignals',
    'assessmentMeasurements',
    'finishAssessment',
  );
  const baseline = await reference.buildGovernanceAssessmentArtifacts({
    ...input,
    includeTopSignals: true,
  });
  const wire = (value) => JSON.parse(JSON.stringify(value));
  assert.deepEqual(wire(result), wire(baseline));
  assert.deepEqual(result.signals, combined);
  assert.equal(
    result.signals.find((s) => s.nodeId === 'a' && s.source === 'conformance')
      .metadata.nested,
    findings[1].metadata.nested,
  );
  const { signals, violations, measurements, assessment } = result;
  assert.equal(core.calculateMetrics, core.calculateGovernanceMetrics);
  assert.deepEqual(
    direct('calculateMetrics', { workspace, profile, signals }),
    measurements,
  );
  dispatched('assessmentMeasurements');
  assert.equal(core.buildRecommendations, core.buildGovernanceRecommendations);
  assert.deepEqual(
    direct('buildRecommendations', violations, measurements),
    result.recommendations,
  );
  dispatched('recommendations');
  const topIssues = direct('buildTopIssues', signals);
  assert.deepEqual(wire(topIssues), wire(assessment.topIssues));
  assert.deepEqual(
    wire(direct('buildTopSignals', signals)),
    wire(assessment.topSignals),
  );
  dispatched('topGroups', 'topGroups');
  assert.equal(core.calculateGovernanceHealth, core.calculateHealthScore);
  const health = direct(
    'calculateHealthScore',
    measurements,
    profile.metrics,
    profile.health.statusThresholds,
    { topIssues },
  );
  dispatched('calculateHealth');
  assert.deepEqual(wire(health), wire(assessment.health));
  assert.equal(health.explainability.dominantIssues[0], topIssues[0]);

  const scores = [{ id: 'caller', score: 23 }];
  for (const reportType of [
    'health',
    'ownership',
    'boundaries',
    'architecture',
  ]) {
    const includeTopSignals = reportType !== 'health';
    const report = direct('buildGovernanceAssessment', {
      ...assessment,
      scores,
      reportType,
      includeTopSignals,
    });
    const filters =
      reportType === 'health' ? [] : Array(3).fill('reportIndices');
    dispatched(
      ...filters,
      'signalBreakdown',
      'metricBreakdown',
      'topGroups',
      ...(includeTopSignals ? ['topGroups'] : []),
    );
    assert.equal(report.scores[0], scores[0]);
    assert.notEqual(report.scores, scores);
    assert.equal(report.health, assessment.health);
    assert.equal(Object.hasOwn(report, 'topSignals'), includeTopSignals);
    for (const key of ['signals', 'measurements', 'violations']) {
      if (!filters.length) assert.equal(report[key], assessment[key]);
      for (const record of report[key])
        assert.ok(assessment[key].includes(record));
    }
  }
  const opaque = { lookup: () => 42 };
  direct('buildMetricBreakdown', [{}]);
  direct('buildSignalBreakdown', [{}]);
  direct(
    'calculateHealthScore',
    measurements,
    {},
    {},
    { topIssues, subjectHotspotLimit: 1.5 },
  );
  assert.throws(
    () =>
      core.buildGovernancePolicySignals([
        { ...original[0], reference: { relatedNodeIds: {} } },
      ]),
    TypeError,
  );
  const unsafe = { ...sample, metadata: { opaque } };
  const [signal] = core.buildGovernanceConformanceSignals({
    extractedAt: createdAt,
    findings: [unsafe],
  });
  assert.equal(signal.metadata.opaque, opaque);
  assert.equal(core.mergeGovernanceSignals([signal])[0], signal);
  const selected = { ...signal, category: 'ownership' };
  assert.equal(
    core.filterSignalsForReportType([selected], 'ownership')[0],
    selected,
  );
  dispatched('mergeAssessmentSignals', 'reportIndices');
  const reason = new Error('getter');
  let reads = 0;
  const group = [signal];
  Object.defineProperty(group, 0, {
    get() {
      reads++;
      throw reason;
    },
  });
  assert.throws(
    () => core.mergeGovernanceSignals(group),
    (e) => e === reason,
  );
  assert.equal(reads, 1);
  assert.throws(
    () => core.buildGovernanceConformanceSignals({ findings: [null] }),
    TypeError,
  );
  dispatched();
}
