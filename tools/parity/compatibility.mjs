// Run on the actual consumer runtime, outside the Nx toolchain.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import * as core from '../../packages/governance/core/dist/index.js';
import {
  cases,
  verifyCase,
  verifyRuntimeSurface,
} from '../../packages/governance/core/tests/conformance/replay.ts';
import { verifyCallbackBoundary } from '../../packages/governance/core/tests/conformance/callbacks.mjs';

const [platform, arch, major] = process.argv.slice(2);
console.log(process.platform, process.arch, process.version, process.release.lts);
assert.equal(process.platform, platform);
assert.equal(process.arch, arch);
assert.equal(process.versions.node.split('.')[0], major);
assert.ok(process.release.lts);

verifyRuntimeSurface(core);
for (const entry of cases) await verifyCase(core, entry);
await verifyCallbackBoundary(core, core, core.buildGovernanceAssessmentArtifacts);
console.log('Core JS passed', cases.length, 'cases and callback checks');

// Exercise the raw local addon and facade independently of release selection.
await import('../governance-cargo/check-binding.mjs');
console.log('Core Node-API passed', cases.length, 'cases and callback checks');

const root = process.env.RUNNER_TEMP;
const agov = join(root, 'agov', 'bin', platform === 'win32' ? 'agov.exe' : 'agov');
const cwd = mkdtempSync(join(root, 'agov consumer '));
try {
  const write = (file, value) => writeFileSync(join(cwd, file), JSON.stringify(value));
  write('governance.workspace.json', {
    schemaVersion: 1,
    workspace: { name: 'shop' },
    nodes: [{ id: 'cart' }],
    relations: [],
  });
  write('governance.profile.json', {
    name: 'local',
    layers: ['model'],
    allowedDomainDependencies: { '*': [] },
    ownership: { required: false },
    health: { statusThresholds: { goodMinScore: 85, warningMinScore: 70 } },
    metrics: { 'ownership-coverage': 1 },
  });

  // Windows treats Path and PATH as the same variable.
  const env = Object.fromEntries(
    Object.entries(process.env).filter(
      ([key]) => !['PATH', 'AGOV_NODE_CLI'].includes(key.toUpperCase()),
    ),
  );
  const args = ['assess', '--format', 'json', '--output', 'report with spaces.json'];
  const native = spawnSync(agov, args, {
    cwd,
    env: { ...env, PATH: join(cwd, 'empty') },
    encoding: 'utf8',
  });
  if (native.error) throw native.error;
  assert.equal(native.status, 0, native.stderr);
  assert.equal(native.stdout, '');
  const report = JSON.parse(readFileSync(join(cwd, args.at(-1)), 'utf8'));
  assert.equal(report.success, true);
  assert.equal(report.assessment.workspace.name, 'shop');
  assert.equal(report.graph.nodes[0].id, 'cart');

  // Use a controlled host to verify process boundaries without downloading
  // an adapter, executing repository config or coupling CI to an npm release.
  const script = join(cwd, 'compatibility host.mjs');
  writeFileSync(
    script,
    [
      'console.log(JSON.stringify({version: process.version, args: process.argv.slice(2)}));',
      'console.error("host diagnostic");',
      'process.exitCode = 1;',
    ].join('\n'),
  );
  const bridgeArgs = [...args, '--adapter', 'test-adapter'];
  const host = spawnSync(agov, bridgeArgs, {
    cwd,
    env: { ...process.env, AGOV_NODE_CLI: script },
    encoding: 'utf8',
  });
  if (host.error) throw host.error;
  assert.equal(host.status, 1, host.stderr);
  assert.equal(host.stderr.trim(), 'host diagnostic');
  assert.deepEqual(JSON.parse(host.stdout), { version: process.version, args: bridgeArgs });
  console.log('Installed agov passed native assessment and Node host checks');
} finally {
  rmSync(cwd, { force: true, recursive: true });
}
