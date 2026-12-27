import assert from 'node:assert/strict';
import { cases } from './replay.ts';

// Trace each call independently. A process-wide trace could pass even if the
// direct exports silently fall back and only the assessment uses the addon.
export async function verifyGraphPolicy(reference, core, binding) {
  const calls = [];
  const originals = {};
  if (binding) {
    for (const name of [
      'assessmentWorkspace',
      'assessPolicy',
      'evaluatePolicies',
    ]) {
      originals[name] = binding[name];
      binding[name] = (...args) => {
        calls.push(name);
        return originals[name](...args);
      };
    }
  }
  try {
    await compare(reference, core, (...expected) =>
      assert.deepEqual(calls.splice(0), binding ? expected : []),
    );
  } finally {
    if (binding) Object.assign(binding, originals);
  }
}

async function compare(reference, core, dispatched) {
  const [workspace, profile] = cases.find(
    (c) => c.id === 'built-in-policy-findings',
  ).args;
  const metadata = { ref: 0 };
  const diagnostics = [
    { code: 'z', message: 'first' },
    { code: 'a', message: 'second' },
  ];
  const raw = {
    nodes: [{ id: 'a' }, { id: 'b' }, { id: 'a', name: 'winner', metadata }],
    relations: [
      { id: 'edge', sourceNodeId: 'b', targetNodeId: 'a' },
      { sourceNodeId: 'b', targetNodeId: 'a' },
      { id: 'edge', sourceNodeId: 'a', targetNodeId: 'external', metadata },
    ],
    diagnostics,
  };
  for (const input of [raw, { workspace: raw }]) {
    const graph = core.normalizeGovernanceGraph(input);
    assert.deepEqual(graph, reference.normalizeGovernanceGraph(input));
    dispatched('assessmentWorkspace');
    assert.equal(graph.nodes[0].metadata, metadata);
    assert.equal(graph.relations[0].metadata, metadata);
    for (const build of [
      core.buildGovernanceWorkspace,
      core.buildGovernanceInventory,
      core.normalizeGovernanceWorkspace,
      core.buildGovernanceWorkspaceFromAdapterResult,
    ]) {
      assert.equal(build, core.buildGovernanceWorkspace);
      const result = build(input);
      assert.deepEqual(result, reference.buildGovernanceWorkspace(input));
      assert.equal(result.diagnostics, diagnostics);
      assert.notEqual(result.nodes[0], graph.nodes[0]);
      assert.equal(result.nodes[0].metadata, metadata);
      dispatched('assessmentWorkspace');
    }
  }

  let reads = 0;
  const error = new RangeError('unexpected header');
  const guarded = {
    ...raw,
    get workspaceRoot() {
      reads++;
      throw error;
    },
  };
  assert.deepEqual(
    core.normalizeGovernanceGraph(guarded),
    reference.normalizeGovernanceGraph(raw),
  );
  assert.equal(reads, 0);
  assert.throws(
    () => core.buildGovernanceWorkspace(guarded),
    (e) => e === error,
  );
  assert.equal(reads, 1);
  const id = {};
  assert.equal(core.buildGovernanceWorkspace({ workspaceId: id }).id, id);
  for (const normalize of [
    core.normalizeGovernanceGraph,
    core.buildGovernanceWorkspace,
  ]) {
    const malformed = normalize({
      nodes: [{ id }, { id }, { id: {} }],
      relations: [{ sourceNodeId: id }],
    });
    assert.equal(malformed.nodes.length, 2);
    assert.equal(malformed.nodes[0].id, id);
    assert.equal(malformed.relations[0].sourceNodeId, id);
    assert.equal(
      normalize({ nodes: [{ id: 'one', name: id }] }).nodes[0].name,
      id,
    );
    assert.throws(() => normalize({ nodes: [null] }), TypeError);
  }
  dispatched();

  const expected = reference.evaluateGovernancePolicies(workspace, profile);
  const context = { workspace, profile };
  assert.equal(
    core.evaluateGovernancePolicies,
    core.evaluateBuiltInGovernancePolicies,
  );
  assert.deepEqual(
    core.evaluateGovernancePolicies(workspace, profile),
    expected,
  );
  dispatched('evaluatePolicies');
  for (const evaluate of [
    core.evaluateGovernancePolicies,
    core.evaluateBuiltInGovernancePolicies,
    core.evaluateCoreBuiltInPolicyViolations,
  ]) {
    assert.deepEqual(evaluate(context), expected);
    dispatched('evaluatePolicies');
    assert.deepEqual(evaluate({ workspace }), []);
    assert.throws(
      () => evaluate({ workspace, profile: { ...profile, layers: {} } }),
      TypeError,
    );
    assert.deepEqual(
      evaluate({
        get workspace() {
          throw error;
        },
      }),
      [],
    );
    assert.deepEqual(
      evaluate({
        workspace: { ...workspace, metadata: { value: 1n } },
        profile,
      }),
      expected,
    );
    dispatched();
    const [, invalid] = cases.find((c) => c.id === 'invalid-rule-pattern').args;
    assert.throws(() => evaluate({ workspace, profile: invalid }), SyntaxError);
    dispatched('evaluatePolicies');
  }
  const accesses = [];
  const observed = new Proxy(context, {
    has(target, key) {
      accesses.push(key);
      return Reflect.has(target, key);
    },
  });
  assert.deepEqual(core.evaluateGovernancePolicies(observed), expected);
  assert.deepEqual(accesses, ['workspace']);
  dispatched();

  const [allRules] = structuredClone(
    cases.find((c) => c.id === 'all-built-in-rules').args,
  );
  for (const group of ['nodes', 'relations']) {
    const malformed = structuredClone(allRules);
    delete malformed.workspace[group][0].metadata;
    assert.throws(
      () => core.evaluateCoreBuiltInPolicyViolations(malformed),
      TypeError,
    );
    dispatched();
  }
  for (const explicit of [false, true]) {
    if (explicit) allRules.profile.allowedLayerDependencies = { domain: [] };
    const violations = core.evaluateCoreBuiltInPolicyViolations(allRules);
    assert.equal(
      JSON.stringify(violations),
      JSON.stringify(reference.evaluateCoreBuiltInPolicyViolations(allRules)),
    );
    dispatched('evaluatePolicies');
    const prefixes =
      allRules.profile.rules['tag-convention'].options.allowedPrefixes;
    assert.equal(
      violations.find((v) => v.details?.allowedPrefixes).details
        .allowedPrefixes,
      prefixes,
    );
    if (explicit)
      assert.equal(
        violations.find((v) => v.details?.allowedTargets).details
          .allowedTargets,
        allRules.profile.allowedLayerDependencies.domain,
      );
  }

  const exception = {
    id: 'waiver',
    source: 'policy',
    scope: { source: 'policy', ruleId: 'ownership-presence', nodeId: 'one' },
    review: {},
  };
  const [finding] = cases.find(
    (c) => c.operation === 'buildGovernanceConformanceSignals',
  ).args[0].findings;
  const exceptions = [exception];
  const conformanceFindings = [finding];
  for (const extra of [
    {},
    { exceptions },
    { conformanceFindings },
    { exceptions, conformanceFindings },
  ]) {
    const input = {
      ...context,
      ...extra,
      asOf: new Date('2026-01-01T00:00:00Z'),
    };
    const result = await core.buildGovernanceAssessmentArtifacts(input);
    const baseline = await reference.buildGovernanceAssessmentArtifacts(input);
    const application = result.exceptionApplication;
    assert.deepEqual(application, baseline.exceptionApplication);
    if (extra.exceptions || extra.conformanceFindings)
      assert.equal(
        JSON.stringify(application),
        JSON.stringify(baseline.exceptionApplication),
      );
    assert.deepEqual(result.violations, baseline.violations);
    assert.equal(result.workspace, workspace);
    if (extra.exceptions) {
      assert.equal(application.declaredExceptions[0], exception);
      assert.equal(application.suppressedPolicyViolations.length, 1);
    }
    if (extra.conformanceFindings)
      assert.equal(application.activeConformanceFindings[0], finding);
    dispatched(
      extra.exceptions || extra.conformanceFindings
        ? 'evaluatePolicies'
        : 'assessPolicy',
    );
  }
  const result = await core.buildGovernanceAssessmentArtifacts({
    workspaceAdapterResult: raw,
    profile,
    diagnostics,
  });
  assert.deepEqual(result.workspace, reference.buildGovernanceWorkspace(raw));
  assert.deepEqual(result.diagnostics, diagnostics);
  dispatched('assessmentWorkspace', 'assessPolicy');
  const order = [];
  await assert.rejects(
    core.buildGovernanceAssessmentArtifacts({
      workspace,
      get profile() {
        order.push('profile');
        return profile;
      },
      get exceptions() {
        order.push('exceptions');
        throw error;
      },
    }),
    (e) => e === error,
  );
  assert.deepEqual(order, ['profile', 'exceptions']);
  dispatched();
}
