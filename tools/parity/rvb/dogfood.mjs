// Optional after the registry proof. Use the public API from the installed consumer.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join } from 'node:path';

const require = createRequire(join(process.cwd(), 'package.json'));
const api = require('@anarchitects/governance-core/architecture');
const receipt = JSON.parse(readFileSync('results.json'));
const proof = receipt.results.find((row) => row.proof === 'node' && row.baseline === 'consumer');
assert.ok(proof?.runtime && proof.lock && receipt.source, 'Expected a pinned consumer observation');
const { environment, plan } = JSON.parse(
  readFileSync(
    new URL(
      '../../../packages/governance/core/rust/tests/fixtures/generation.json',
      import.meta.url,
    ),
  ),
);
// Keep the v1 reviewed realization and required-evidence predicate from the synthetic example.
const [intent, implementation, checks] = environment.inventories;
const claim = plan.expectations.find((e) => e.id === 'test');
claim.id = 'installed-core';
claim.diagnosticRef = 'governance/117/node';
plan.expectations = [claim];
plan.mappings = [plan.mappings.find((m) => m.id === claim.mappingId)];
environment.links = environment.links.filter((l) => l.id === plan.mappings[0].candidateIds[0]);
environment.requirements = environment.requirements.filter(
  (r) => r.id === claim.evidence.requirementId,
);
const expected = receipt.operational.node;
intent.workspace.nodes[0].name = 'Installed Core compatibility';
intent.workspace.nodes[0].metadata = {
  node: expected,
  os: process.platform,
  arch: process.arch,
  yarn: receipt.operational.yarn,
};
const artifact = implementation.workspace.nodes[0];
artifact.name = 'Published Core';
artifact.metadata.digest = proof.lock;
artifact.metadata.packages = proof.artifacts;
implementation.workspace.nodes = [artifact];
implementation.workspace.relations = [];
const run = checks.workspace.nodes[0];
run.name = 'Registry consumer proof';
run.metadata = { runtime: proof.runtime, environment: receipt.environment, source: receipt.source };
checks.revision = claim.evidence.revision = receipt.proofDigest;
const observation = run.evidence.find((e) => e.id === claim.evidence.evidenceId);
run.evidence = [observation];
const matches =
  proof.runtime.version === expected &&
  proof.runtime.os === process.platform &&
  proof.runtime.arch === process.arch &&
  proof.lock === receipt.results[0].lock;
observation.metadata.conclusion = proof.status === 'passed' && matches ? 'success' : 'failure';
if (!['passed', 'failed'].includes(proof.status)) run.evidence = [];
environment.asOf = new Date(receipt.observed).toISOString();
const context = {
  baseline: {
    id: 'rvb-example',
    revision: '1',
    approvalId: 'synthetic',
    environmentId: environment.id,
    ruleVersion: '1',
  },
  extensions: { observer: '1.0' },
};
const capture = (env) => api.captureArchitectureBaseline(env, plan, context);
const reconcile = (env) => api.reconcileArchitecture(env, plan);
const outcome = (env) => reconcile(env).outcomes[0].status;
const actual = outcome(environment);
if (proof.status === 'passed') assert.equal(actual, 'satisfied');
const changed = structuredClone(environment);
changed.asOf = new Date(Date.parse(environment.asOf) + 1000).toISOString();
const sample = changed.inventories[2].workspace.nodes[0];
sample.evidence = [
  { ...observation, metadata: { ...observation.metadata, conclusion: 'failure' } },
];
const drift = api.compareArchitectureBaselines(capture(environment), capture(changed));
const advice = api.proposeRemediation(reconcile(changed));
const failure = outcome(changed);
sample.evidence[0].metadata.status = 'stale';
const stale = outcome(changed);
sample.evidence = [];
const missing = outcome(changed);
assert.equal(failure, 'violated');
assert.equal(stale, 'unverified');
assert.equal(missing, 'unverified');
if (actual === 'satisfied') assert.equal(drift.status, 'changed');
assert.ok(advice.proposals.length);
console.log(
  JSON.stringify({
    actual,
    synthetic: {
      failure,
      missing,
      stale,
      drift: drift.status,
      steps: advice.steps.map((step) => step.kind),
    },
  }),
);
