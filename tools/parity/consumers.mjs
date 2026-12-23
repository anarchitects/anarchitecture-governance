// Adapted from Community #810. Run in a new process after each clean installation.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, readFileSync, writeFileSync, realpathSync, unlinkSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { verifyCoreSurface } from '../fixtures/verify-core-surface.mjs';
import { verifyCallbackBoundary } from '../../packages/governance/core/tests/conformance/callbacks.mjs';
import { surface } from '../../packages/governance/core/tests/conformance/replay.ts';

const [label] = process.argv.slice(2);
const source = label.startsWith('source-');
const version = label === 'rollback' ? '0.4.4' : '0.4.5';
const native = process.platform === 'darwin' && label !== 'rollback';
const core = '@anarchitects/governance-core';
const root = resolve('node_modules', core);
const manifest = join(root, 'package.json');
const read = (file) => JSON.parse(readFileSync(file));
const { consumers, plugins } = read('versions.json');
const pkg = read(manifest);
assert.equal(pkg.name, core);
assert.equal(pkg.version, version);
const lock = read('package-lock.json').packages;
const archive = 'packs/' + (label.endsWith('candidate') ? 'candidate' : version) + '.tgz';
assert.equal(
  lock['node_modules/' + core].integrity,
  'sha512-' + createHash('sha512').update(readFileSync(archive)).digest('base64'),
);
assert.deepEqual(
  Object.keys(lock).filter((key) => key.endsWith('node_modules/' + core)),
  ['node_modules/' + core],
);
function checkConsumer(name, pin, range) {
  const file = resolve('node_modules/@anarchitects', name, 'package.json');
  const actual = read(file);
  assert.equal(actual.version, pin, name);
  if (range) assert.equal(actual.dependencies[core], range, name);
  assert.equal(realpathSync(createRequire(file).resolve(core + '/package.json')), manifest, name);
}
for (const [name, pins] of Object.entries(consumers))
  checkConsumer('governance-' + name, pins[source ? 0 : 1], source ? '^0.4.5' : null);
for (const [name, pin] of Object.entries(plugins)) checkConsumer(name, pin, '0.4.1');
assert.deepEqual(
  Object.keys(read('package.json').overrides).sort(),
  Object.keys(plugins)
    .map((n) => '@anarchitects/' + n)
    .sort(),
);

const trace = resolve('calls.jsonl');
const preload = resolve('tools/governance-cargo/trace-candidate.cjs');
const addon = join(root, 'bindings/napi/dist/native/governance-core.node');
function checkTrace(name) {
  if (!native) return assert.equal(existsSync(trace), false, name);
  const calls = readFileSync(trace, 'utf8')
    .trim()
    .split('\n')
    .map((line) => JSON.parse(line));
  assert.ok(calls.length > 0 && calls.every((call) => call.filename === addon), name);
  unlinkSync(trace);
}
function invoke(name, args, options = {}, exit = 0, bin = process.execPath) {
  const env = {
    ...process.env,
    GOVERNANCE_NATIVE_TRACE: trace,
    NODE_OPTIONS: '--require=' + JSON.stringify(preload),
  };
  let output;
  try {
    output = execFileSync(bin, args, {
      ...options,
      env,
      encoding: 'utf8',
      maxBuffer: 32 * 1024 * 1024,
    });
    assert.equal(exit, 0, name);
  } catch (error) {
    if (!exit || error.status !== exit) throw error;
    output = error.stdout;
  }
  checkTrace(name);
  return output;
}
const entries = Object.values(surface);
const values = entries.flatMap((group) => group.values);
const types = entries.flatMap((group) => group.types);
const negative = readFileSync('packages/governance/core/tests/public-api.types.ts', 'utf8');
writeFileSync('contracts.mts', negative.replaceAll('../src/index.js', core));
writeFileSync(
  'exports.mts',
  `import { ${values.join(', ')} } from '${core}';\nimport type { ${types.join(', ')} } from '${core}';`,
);
writeFileSync(
  'tsconfig.json',
  JSON.stringify({
    compilerOptions: { strict: true, noEmit: true, module: 'NodeNext', types: [] },
    files: ['contracts.mts', 'exports.mts'],
  }),
);
execFileSync(process.execPath, ['node_modules/typescript/bin/tsc', '-p', 'tsconfig.json'], {
  stdio: 'inherit',
});
process.env.GOVERNANCE_NATIVE_TRACE = trace;
await import('../governance-cargo/trace-candidate.cjs');
const api = await import(core);
assert.equal(
  createRequire(import.meta.url)(core).buildGovernanceWorkspace,
  api.buildGovernanceWorkspace,
);
// These values must stay in JS even when the addon is available. Run before the
// first portable call so the once-per-operation trace detects accidental encoding.
const cycle = {};
cycle.self = cycle;
const opaque = [
  cycle,
  {
    toJSON() {
      throw new Error('Unexpected serializer call');
    },
  },
  new Proxy(
    {},
    {
      ownKeys() {
        throw new Error('Unexpected proxy traversal');
      },
    },
  ),
  { count: 2n },
  {
    get value() {
      throw new Error('Unexpected metadata read');
    },
  },
];
for (const metadata of opaque) {
  const workspace = api.buildGovernanceWorkspace({ metadata, nodes: [{ id: 'opaque', metadata }] });
  assert.equal(workspace.metadata, metadata);
  assert.equal(workspace.nodes[0].metadata, metadata);
}
let reads = 0;
const accessed = api.buildGovernanceWorkspace({
  get metadata() {
    reads++;
    return cycle;
  },
});
assert.equal(accessed.metadata, cycle);
assert.equal(reads, 1);
const thrown = new Error('getter');
assert.throws(
  () =>
    api.buildGovernanceWorkspace({
      get metadata() {
        throw thrown;
      },
    }),
  (error) => error === thrown,
);
assert.equal(existsSync(trace), false, 'JS-only input reached the addon');
const result = await verifyCoreSurface(root, pkg, api);
assert.deepEqual(result, { exports: 330, cases: 43 });
const js = await import(pathToFileURL(join(root, 'dist/index.js')));
await verifyCallbackBoundary(js, api, api.buildGovernanceAssessmentArtifacts);
checkTrace('root');
if (label === 'source-candidate') {
  const verify = 'tools/governance-cargo/verify-portable-entry.mjs';
  const fallback = (...args) => execFileSync(process.execPath, args, { stdio: 'inherit' });
  fallback('--no-addons', verify, '.');
  if (!native) fallback(verify, '.');
  for (const tuple of [
    ['darwin', 'x64', process.version],
    ['darwin', 'arm64', 'v22.0.0'],
  ])
    fallback(verify, '.', ...tuple);
}

function summary(assessment, diagnostics) {
  const workspace = assessment.workspace;
  assert.ok(workspace.nodes.length && assessment.measurements.length);
  return {
    id: workspace.id,
    nodes: workspace.nodes.map((n) => n.id),
    relations: workspace.relations.map((r) => [r.id, r.sourceNodeId, r.targetNodeId, r.kind]),
    diagnostics: (diagnostics ?? workspace.diagnostics ?? []).map((d) => [
      d.code,
      d.severity,
      d.message,
    ]),
    violations: assessment.violations.map((v) => [v.id, v.ruleId, v.severity]),
    measurements: assessment.measurements.map((m) => [m.id, m.score, m.sourcePluginId]),
    health: assessment.health,
  };
}
const results = {};
for (const [dir, tech] of [
  ['ts', 'typescript'],
  ['dbt', 'dbt'],
]) {
  const body = JSON.parse(
    invoke(
      dir,
      [
        resolve('node_modules/.bin/agov'),
        'assess',
        '--config',
        'agov.config.json',
        '--format',
        'json',
      ],
      { cwd: resolve(dir) },
      dir === 'dbt' ? 1 : 0,
    ),
  );
  assert.equal(body.command, 'assess');
  assert.ok(
    body.assessment.measurements.some((m) => m.sourcePluginId === 'governance-extension:' + tech),
  );
  results[dir] = summary(body.assessment);
}
const runtime = JSON.parse(
  invoke('runtime', [realpathSync('node_modules/.bin/dbt-governance-runtime')], {
    input: JSON.stringify({ adapter: { paths: { projectDir: resolve('dbt') } } }),
  }),
);
assert.equal(runtime.ok, true);
results.runtime = summary(runtime.assessment, runtime.diagnostics);
assert.deepEqual(results.runtime.nodes, results.dbt.nodes);
const host = JSON.parse(
  invoke(
    'python',
    ['-B', 'tools/parity/host.py', source ? 'current' : 'prior'],
    {},
    0,
    process.env.PARITY_PYTHON,
  ),
);
assert.equal(host.host, source ? '0.0.11' : '0.0.10');
results.python = summary(host.output.assessment, host.output.diagnostics);
assert.deepEqual(results.python, results.runtime);
const nx = invoke(
  'nx',
  [
    resolve('node_modules/.bin/nx'),
    'run',
    'candidate-consumer:health',
    '--skipNxCache',
    '--output-style=static',
  ],
  { cwd: resolve('nx-fixture') },
);
const report = JSON.parse(nx.match(/^\{[\s\S]*?^\}/m)?.[0] ?? 'null');
assert.ok(report?.workspace.nodes.some((n) => n.id === 'candidate-consumer'));
results.nxHealth = report.health.score;
if (label === 'source-candidate') {
  unlinkSync(addon);
  const attempt = execFileSync(
    process.execPath,
    [
      '--input-type=module',
      '-e',
      `try {await import('${core}'); console.log('js')} catch(e){console.log(e.code)}`,
    ],
    { encoding: 'utf8' },
  );
  assert.equal(attempt.trim(), native ? 'MODULE_NOT_FOUND' : 'js');
}
writeFileSync(label + '.json', JSON.stringify(results, null, 2));
console.log(
  label,
  native ? 'native' : 'JS',
  result,
  'health',
  results.ts.health.score,
  results.dbt.health.score,
  results.runtime.health.score,
  results.nxHealth,
);
