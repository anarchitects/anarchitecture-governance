import { verifyArchitecture } from '../../packages/governance/core/tests/conformance/architecture.mjs';
import assert from 'node:assert/strict';
import * as core from '../../packages/governance/core/dist/index.js';

import {
  cases,
  verifyCase,
  verifyRuntimeSurface,
} from '../../packages/governance/core/tests/conformance/replay.ts';
import { verifyCallbackBoundary } from '../../packages/governance/core/tests/conformance/callbacks.mjs';
import { verifySignalsAndReports } from '../../packages/governance/core/tests/conformance/signals-reports.mjs';
import { verifyGraphPolicy } from '../../packages/governance/core/tests/conformance/graph-policy.mjs';

const directory = process.argv.includes('--wasm') ? 'portable' : 'host';
const base = new URL(
  `../../packages/governance/core/${directory}/`,
  import.meta.url,
);
const facade = await import(new URL('index.mjs', base));
const { binding } = await import(new URL('binding.mjs', base));
if (directory === 'portable') {
  const wasm = await import(
    new URL('anarchitects_governance_core_napi.js', base)
  );
  assert.equal(binding.assessmentWorkspace, wasm.assessmentWorkspace);
}
assert.equal(binding.builtInRulePackId(), core.CORE_BUILT_IN_RULE_PACK_ID);

verifyArchitecture(await import(new URL('architecture.mjs', base)));
verifyRuntimeSurface(facade);
await verifyGraphPolicy(core, facade, binding);
await verifySignalsAndReports(core, facade, binding);
for (const entry of cases) await verifyCase(facade, entry);
assert.equal(
  facade.evaluateBuiltInGovernancePolicies,
  facade.evaluateGovernancePolicies,
);
assert.equal(facade.calculateMetrics, facade.calculateGovernanceMetrics);
assert.equal(
  facade.normalizeGovernanceWorkspace,
  facade.buildGovernanceWorkspace,
);
const metadata = { ref: 0 };
const tags = ['api'];
const workspace = facade.buildGovernanceWorkspace({
  nodes: [{ id: 'api', tags, metadata }],
  metadata,
});
assert.equal(workspace.metadata, metadata);
assert.equal(workspace.nodes[0].metadata, metadata);
assert.equal(workspace.nodes[0].tags, tags);
await verifyCallbackBoundary(
  core,
  facade,
  facade.buildGovernanceAssessmentArtifacts,
);
