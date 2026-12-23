// Populate a dedicated public dependency cache. npm ci replays these locks offline on both hosts.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync, copyFileSync, unlinkSync } from 'node:fs';
import { join, resolve } from 'node:path';

const bundle = resolve('bundle');
const { consumers, plugins } = JSON.parse(readFileSync(join(bundle, 'versions.json')));
const core = '@anarchitects/governance-core';
const cache = resolve(bundle, '../npm');
const npm = (...args) =>
  execFileSync(
    'npm',
    [
      ...args,
      '--ignore-scripts',
      '--no-fund',
      '--no-audit',
      '--prefer-offline',
      '--cache',
      cache,
      '--registry=https://registry.npmjs.org/',
    ],
    { cwd: bundle, stdio: 'inherit' },
  );
mkdirSync(join(bundle, 'locks'));
for (const [label, source, version] of [
  ['source-baseline', true, '0.4.5'],
  ['source-candidate', true, 'candidate'],
  ['published-baseline', false, '0.4.5'],
  ['published-candidate', false, 'candidate'],
  ['rollback', false, '0.4.4'],
]) {
  const pkg = {
    name: 'core-parity',
    private: true,
    type: 'module',
    version: '1.0.0',
    dependencies: {
      [core]: 'file:packs/' + version + '.tgz',
      nx: '24.0.6',
      '@nx/devkit': '24.0.6',
      typescript: '6.0.3',
    },
    overrides: {},
  };
  for (const [name, pin] of Object.entries(plugins)) {
    const id = '@anarchitects/' + name;
    pkg.dependencies[id] = pin;
    pkg.overrides[id] = { [core]: '$' + core };
  }
  for (const [name, [current, prior]] of Object.entries(consumers)) {
    pkg.dependencies['@anarchitects/governance-' + name] = source
      ? 'file:packs/anarchitects-governance-' + name + '-' + current + '.tgz'
      : prior;
  }
  const manifest = join(bundle, 'package.json');
  const lock = join(bundle, 'package-lock.json');
  writeFileSync(manifest, JSON.stringify(pkg, null, 2));
  npm('install', '--package-lock-only');
  const packages = JSON.parse(readFileSync(lock)).packages;
  for (const [key, entry] of Object.entries(packages)) {
    if (!key) continue;
    assert.ok(
      entry.integrity &&
        (entry.resolved.startsWith('file:packs/') ||
          new URL(entry.resolved).origin === 'https://registry.npmjs.org'),
      key,
    );
  }
  if (version === 'candidate') {
    const before = JSON.parse(
      readFileSync(join(bundle, 'locks', label.replace('-candidate', '-baseline.lock'))),
    ).packages;
    for (const graph of [before, packages]) {
      delete graph[''].dependencies[core];
      delete graph['node_modules/' + core];
    }
    assert.deepEqual(packages, before, 'Only Core can change within a comparison pair');
  }
  for (const [os, cpu] of [
    ['darwin', 'arm64'],
    ['linux', 'x64'],
  ])
    npm('ci', '--os=' + os, '--cpu=' + cpu, ...(os === 'linux' ? ['--libc=glibc'] : []));
  for (const file of [lock, manifest])
    copyFileSync(file, join(bundle, 'locks', label + (file === lock ? '.lock' : '.json')));
  unlinkSync(lock);
  console.log('Prepared', label);
}
