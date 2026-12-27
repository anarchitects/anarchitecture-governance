// Run in a fresh Node process, against an installed tarball. The caller may
// supply a platform tuple to exercise an unqualified lane on the build host.
import assert from 'node:assert/strict';
import { createRequire, Module } from 'node:module';
import { pathToFileURL } from 'node:url';
import { join, resolve } from 'node:path';
import { readFileSync } from 'node:fs';
import {
  cases,
  verifyCase,
  verifyRuntimeSurface,
} from '../../packages/governance/core/tests/conformance/replay.ts';

import { verifyCallbackBoundary } from '../../packages/governance/core/tests/conformance/callbacks.mjs';
import { verifySignalsAndReports } from '../../packages/governance/core/tests/conformance/signals-reports.mjs';
import { verifyGraphPolicy } from '../../packages/governance/core/tests/conformance/graph-policy.mjs';

const [consumer, platform, arch, version] = process.argv.slice(2);
const rejectAddon = platform === '--reject-addon';
let rejected = 0;
if (platform && !rejectAddon) {
  for (const [key, value] of Object.entries({ platform, arch, version }))
    Object.defineProperty(process, key, { value });
}
const loadAddon = Module._extensions['.node'];
Module._extensions['.node'] = function (module, filename) {
  if (rejectAddon && filename.endsWith('/governance-core.node')) {
    rejected++;
    throw Object.assign(new Error('Test loader rejected addon'), {
      code: arch ?? 'ERR_DLOPEN_FAILED',
    });
  }
  assert.ok(
    !filename.endsWith('/governance-core.node'),
    'Portable entry tried to load the native addon',
  );
  return loadAddon(module, filename);
};
const root = resolve(consumer);
const manifest = JSON.parse(
  readFileSync(
    join(root, 'node_modules/@anarchitects/governance-core/package.json'),
  ),
);
for (const field of ['os', 'cpu', 'engines']) assert.ok(!(field in manifest));
const entry = pathToFileURL(join(root, 'consumer.mjs'));
if (rejectAddon && arch === 'ERR_UNEXPECTED') {
  await assert.rejects(import(entry), { code: arch });
  assert.equal(rejected, 1);
  console.log('Unexpected addon error propagated');
  process.exit(0);
}
const installed = await import(entry);
verifyRuntimeSurface(installed);
const js = await import(
  pathToFileURL(
    join(root, 'node_modules/@anarchitects/governance-core/dist/index.js'),
  )
);
for (const key of Object.keys(js)) assert.equal(installed[key], js[key], key);
await verifyGraphPolicy(js, installed);
await verifySignalsAndReports(js, installed);
for (const test of cases) await verifyCase(installed, test);
await verifyCallbackBoundary(
  js,
  installed,
  installed.buildGovernanceAssessmentArtifacts,
);
if (process.features.require_module) {
  const required = createRequire(entry)('@anarchitects/governance-core');
  assert.equal(required.buildGovernanceWorkspace, js.buildGovernanceWorkspace);
}
assert.equal(rejected, rejectAddon ? 1 : 0);
const observed = [process.platform, process.arch, process.version].join('/');
console.log(
  `Portable JS passed ${cases.length} cases (${platform ? 'simulated ' + platform : 'runtime'}: ${observed})`,
);
