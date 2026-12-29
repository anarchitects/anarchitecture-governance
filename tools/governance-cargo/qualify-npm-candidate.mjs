import { verifyArchitecture } from '../../packages/governance/core/tests/conformance/architecture.mjs';
// Exercise the portable tarball without workspace linking or registry access.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import {
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  statSync,
  writeFileSync,
} from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { verifyCoreSurface } from '../fixtures/verify-core-surface.mjs';
import { verifyCallbackBoundary } from '../../packages/governance/core/tests/conformance/callbacks.mjs';
import { verifySignalsAndReports } from '../../packages/governance/core/tests/conformance/signals-reports.mjs';
import { verifyGraphPolicy } from '../../packages/governance/core/tests/conformance/graph-policy.mjs';

const read = (file) => readFileSync(file, 'utf8');
const source = resolve(import.meta.dirname, '../../packages/governance/core');
const { name, version } = JSON.parse(read(join(source, 'package.json')));
const archive = resolve(
  source,
  '../../../dist/governance-core-portable',
  `anarchitects-governance-core-${version}.tgz`,
);
const consumer = realpathSync(mkdtempSync(join(tmpdir(), 'core-npm-')));
const root = join(consumer, 'node_modules', name);
const entry = join(consumer, 'consumer.mjs');
const run = (command, args) =>
  execFileSync(command, args, { cwd: consumer, stdio: 'inherit' });

try {
  writeFileSync(
    join(consumer, 'package.json'),
    '{"type":"module","private":true}',
  );
  run('npm', [
    'install',
    '--offline',
    '--ignore-scripts',
    '--no-audit',
    '--no-fund',
    '--no-package-lock',
    '--cache',
    join(consumer, '.npm'),
    archive,
  ]);
  writeFileSync(entry, `export * from '${name}';\n`);
  const require = createRequire(entry);
  const addon = 'bindings/napi/dist/native/governance-core.node';
  const installedAddon = join(root, addon);
  assert.equal(statSync(installedAddon).mode & 0o111, 0);
  assert.ok(
    readFileSync(installedAddon).equals(readFileSync(join(source, addon))),
    'Installed addon differs from the staged native build',
  );
  assert.equal(
    execFileSync('otool', ['-D', installedAddon], { encoding: 'utf8' })
      .trim()
      .split('\n')
      .at(-1),
    '@rpath/governance-core.node',
  );
  const manifest = require(name + '/package.json');
  assert.equal(manifest.name, name);
  assert.equal(manifest.version, version);
  assert.equal(manifest.private, true);
  for (const key of ['nx', 'publishConfig', 'dependencies', 'scripts'])
    assert.ok(!(key in manifest), key);
  assert.deepEqual(manifest.exports, {
    './package.json': './package.json',
    './architecture': {
      types: './dist/architecture.d.ts',
      node: './host/architecture.mjs',
    },
    '.': {
      types: './dist/index.d.ts',
      node: './host/index.mjs',
      default: './dist/index.js',
    },
  });
  assert.deepEqual(Object.keys(manifest.exports['.']), [
    'types',
    'node',
    'default',
  ]);
  for (const file of ['LICENSE', 'README.md'])
    assert.equal(read(join(root, file)), read(join(source, file)));
  const notice = read(join(root, 'NOTICE'));
  assert.ok(notice.startsWith(read(join(source, 'NOTICE'))));
  assert.match(notice, /napi 3\.17\.0 \(MIT\)/);
  assert.match(notice, /wasm-bindgen 0\.2\.130/);
  assert.match(notice, /UNICODE LICENSE V3/);

  const readme = read(join(root, 'README.md'));
  assert.ok(readme.includes(`npm install ${name}@${version}`));
  const example = readme
    .split('## Quick Start')[1]
    .split('```ts\n')[1]
    .split('```')[0];
  writeFileSync(join(consumer, 'example.mts'), example);
  for (const flags of [[], ['--no-addons']]) {
    const printed = execFileSync(process.execPath, [...flags, 'example.mts'], {
      cwd: consumer,
      encoding: 'utf8',
    });
    assert.equal(printed, 'package:api\ndependency\n');
    assert.ok(readme.includes(printed));
  }
  console.log('Packaged npm quick start passed with and without addons');

  // Exercise the same positive and negative contracts as source under NodeNext.
  const types = read(join(source, 'tests/public-api.types.ts'));
  writeFileSync(
    join(consumer, 'consumer.ts'),
    types.replaceAll('../src/index.js', name),
  );
  writeFileSync(
    join(consumer, 'architecture.ts'),
    read(join(source, 'tests/architecture.types.ts')).replaceAll(
      '../src/architecture.js',
      name + '/architecture',
    ),
  );
  run(process.execPath, [
    createRequire(import.meta.url).resolve('typescript/bin/tsc'),
    '--noEmit',
    '--strict',
    '--module',
    'nodenext',
    'consumer.ts',
    'architecture.ts',
    'example.mts',
  ]);

  const trace = join(consumer, 'calls.jsonl');
  process.env.GOVERNANCE_NATIVE_TRACE = trace;
  await import('./trace-candidate.cjs');
  const installed = await import(pathToFileURL(entry));
  const verified = await verifyCoreSurface(root, manifest, installed);
  const js = await import(pathToFileURL(join(root, 'dist/index.js')));
  const binding = require(installedAddon);
  await verifyGraphPolicy(js, installed, binding);
  await verifySignalsAndReports(js, installed, binding);
  await verifyCallbackBoundary(
    js,
    installed,
    installed.buildGovernanceAssessmentArtifacts,
  );
  assert.equal(
    require(name).buildGovernanceWorkspace,
    installed.buildGovernanceWorkspace,
  );
  verifyArchitecture(require(name + '/architecture'));
  const calls = read(trace)
    .trim()
    .split('\n')
    .map((line) => JSON.parse(line));
  for (const call of calls) assert.equal(call.filename, installedAddon);
  assert.deepEqual(calls.map((call) => call.name).sort(), [
    'assessArchitecture',
    'assessEnvironment',
    'assessPolicy',
    'assessmentMeasurements',
    'assessmentSignals',
    'assessmentWorkspace',
    'calculateHealth',
    'captureArchitectureBaseline',
    'compareArchitectureBaselines',
    'conformanceSignals',
    'evaluatePolicies',
    'finishAssessment',
    'graphSignals',
    'mergeAssessmentSignals',
    'metricBreakdown',
    'policySignals',
    'proposeRemediation',
    'recommendations',
    'reconcileArchitecture',
    'reportIndices',
    'signalBreakdown',
    'topGroups',
  ]);
  console.log(
    `Native passed ${verified.exports} exports, ${verified.cases} cases and ${calls.length} traced operations`,
  );

  const verify = join(import.meta.dirname, 'verify-portable-entry.mjs');
  run(process.execPath, ['--no-addons', verify, consumer]);
  for (const code of [
    'ERR_DLOPEN_FAILED',
    'ERR_DLOPEN_DISABLED',
    'ERR_UNEXPECTED',
  ])
    run(process.execPath, [verify, consumer, '--reject-addon', code]);
  run(process.execPath, [verify, consumer, 'linux', 'x64', process.version]);
} finally {
  rmSync(consumer, { recursive: true, force: true });
}
