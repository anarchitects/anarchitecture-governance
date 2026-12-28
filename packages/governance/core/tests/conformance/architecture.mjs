import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const fixture = (name) =>
  JSON.parse(
    readFileSync(
      new URL(`../../rust/tests/fixtures/${name}.json`, import.meta.url),
    ),
  );

export function verifyArchitecture(api) {
  const { environment, plan } = fixture('generation');
  const context = {
    baseline: {
      id: 'engine-policy',
      revision: 'policy-3',
      approvalId: 'review-7',
      environmentId: environment.id,
      ruleVersion: '1',
    },
    extensions: { observer: '1.0' },
  };
  assert.equal(api.assessEnvironment(environment).status, 'covered');
  const duplicate = structuredClone(environment);
  duplicate.inventories.push(duplicate.inventories[0]);
  const invalid = api.reconcileArchitecture(duplicate, plan);
  assert.equal(invalid.status, 'invalid');
  assert.ok(invalid.diagnostics.length);
  assert.throws(() => api.proposeRemediation(invalid), TypeError);
  const assessment = api.assessArchitecture(environment, plan);
  assert.deepEqual(
    assessment.outcomes.map((o) => o.status),
    Array(5).fill('satisfied'),
  );
  const before = api.captureArchitectureBaseline(environment, plan, context);
  assert.deepEqual(
    api.compareArchitectureBaselines(before, structuredClone(before)).changes,
    [],
  );
  const changed = structuredClone(environment);
  changed.asOf = '2026-01-03T00:00:00Z';
  changed.inventories[1].workspace.relations[2].kind = 'dependency';
  const after = api.captureArchitectureBaseline(changed, plan, context);
  const comparison = api.compareArchitectureBaselines(before, after);
  assert.equal(comparison.status, 'changed');
  assert.ok(comparison.changes.length);
  assert.throws(
    () => api.compareArchitectureBaselines(after, before),
    TypeError,
  );
  const report = api.reconcileArchitecture(changed, plan);
  assert.equal(report.coverage.total, 5);
  assert.deepEqual(
    report.findings.map((f) => f.expectation.id),
    ['method-boundary'],
  );
  const advice = api.proposeRemediation(report);
  assert.equal(advice.mode, 'advisory');
  assert.deepEqual(
    advice.steps.map((s) => s.kind),
    ['review', 'verify'],
  );
  assert.deepEqual(advice.proposals[0].findingIds, [report.findings[0].id]);
  assert.deepEqual(api.proposeRemediation(report, { version: 1 }), advice);
  assert.throws(
    () => api.reconcileArchitecture(environment, { ...plan, version: 2 }),
    TypeError,
  );
  assert.throws(
    () =>
      api.assessEnvironment({
        ...environment,
        get id() {
          return assert.fail();
        },
      }),
    TypeError,
  );
  assert.throws(
    () => api.assessEnvironment({ ...environment, extra: () => 1 }),
    TypeError,
  );
  assert.deepEqual({ environment, plan }, fixture('generation'));
}
