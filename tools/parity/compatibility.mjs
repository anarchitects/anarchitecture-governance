// Run on the actual consumer runtime, outside the Nx toolchain.
import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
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

execFileSync(
  process.execPath,
  ['--no-addons', 'tools/governance-cargo/check-binding.mjs', '--wasm'],
  {
    stdio: 'inherit',
  },
);
console.log('Core WASM passed', cases.length, 'cases and callback checks');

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

  // The host and integration are independent installs. Neither needs Node on PATH.
  const worker = join(
    root,
    'dbt',
    'bin',
    platform === 'win32' ? 'agov-adapter-dbt.exe' : 'agov-adapter-dbt',
  );
  const dbt = (command, project, options = {}) => {
    const dir = resolve('packages/governance/dbt/tests/fixtures', project);
    write('integration.json', {
      root: dir,
      adapter: 'dbt',
      adapterOptions: { dbt: { paths: { manifestPath: join(dir, 'manifest.json') }, ...options } },
      extensionOptions: { dbt: { createdAt: '2026-01-01T00:00:00Z' } },
    });
    const output = spawnSync(
      agov,
      [command, '--adapter', 'dbt', '--config', 'integration.json', '--format', 'json'],
      {
        cwd,
        env: { ...env, PATH: join(cwd, 'empty'), AGOV_ADAPTER_DBT: worker },
        encoding: 'utf8',
        maxBuffer: 8 * 1024 * 1024,
      },
    );
    if (output.error) throw output.error;
    return output;
  };
  const pass = dbt('assess', 'simple-project');
  assert.equal(pass.status, 0, pass.stderr);
  assert.equal(pass.stderr, '');
  const assessment = JSON.parse(pass.stdout).assessment;
  assert.equal(assessment.health.score, 62);
  assert.ok(
    assessment.signals.some(
      (s) => s.source === 'extension' && s.createdAt === '2026-01-01T00:00:00.000Z',
    ),
  );
  const block = dbt('check', 'layered-project');
  assert.equal(block.status, 1, block.stderr);
  assert.equal(block.stderr, '');
  const blocked = JSON.parse(block.stdout);
  assert.equal(blocked.success, false);
  assert.equal(blocked.assessment.health.score, 45);
  assert.equal(blocked.graph.nodes.length, 9);
  assert.equal(blocked.graph.relations.length, 8);
  assert.equal(blocked.artifacts.extensionDiagnostics.length, 29);
  const invalid = dbt('check', 'simple-project', { validationMode: 'invalid' });
  assert.equal(invalid.status, 2);
  assert.equal(invalid.stdout, '');
  assert.equal(JSON.parse(invalid.stderr).error.code, 'agov.cli.invalid_config');
  const missing = dbt('check', 'simple-project', { paths: { manifestPath: 'absent.json' } });
  assert.equal(missing.status, 3);
  assert.equal(missing.stdout, '');
  assert.equal(JSON.parse(missing.stderr).error.code, 'agov.cli.workspace_load_failed');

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
  console.log('Installed agov passed native, dynamic dbt and Node host checks');
} finally {
  rmSync(cwd, { force: true, recursive: true });
}
