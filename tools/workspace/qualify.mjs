// Exercise the real projects before #5 without checking in copies or linking workspaces.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { cpSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

const community = resolve(process.env.COMMUNITY_REPO || '../anarchitecture-community');
const revision = '9285dc5d9a8e96aa9554b7a58e82225b6163e37b';
const pkg = 'packages/governance/core';
const core = 'governance-core';
const rust = core + '-rust';
const napi = core + '-napi';
const archive = execFileSync(
  'git',
  [
    '--no-replace-objects',
    '-C',
    community,
    'archive',
    revision,
    'Cargo.lock',
    'Cargo.toml',
    'LICENSE',
    'NOTICE',
    pkg,
    'tools/governance-cargo',
    ':(exclude)' + pkg + '/eslint.config.mjs',
  ],
  { maxBuffer: 16 * 1024 * 1024 },
);

const cwd = mkdtempSync(join(tmpdir(), 'governance-workspace-'));
const read = (file) => readFileSync(join(cwd, file), 'utf8');
// Never reuse the outer task's Nx graph, execution identity or cache.
const env = Object.fromEntries(
  Object.entries(process.env).filter(
    ([key]) => !key.startsWith('NX_') || key === 'NX_ISOLATE_PLUGINS',
  ),
);
Object.assign(env, {
  NX_DAEMON: 'false',
  NX_NO_CLOUD: 'true',
  NX_ANALYTICS: 'false',
  YARN_ENABLE_NETWORK: 'false',
  YARN_ENABLE_IMMUTABLE_INSTALLS: 'false',
  npm_config_cache: join(cwd, '.nx/npm'),
  npm_config_offline: 'true',
  CARGO_NET_OFFLINE: 'true',
});
delete env.PR_TITLE;
const run = (...args) => execFileSync('yarn', args, { cwd, env, stdio: 'inherit' });
const affected = (file) =>
  JSON.parse(
    execFileSync('yarn', ['nx', 'show', 'projects', '--affected', '--files=' + file, '--json'], {
      cwd,
      env,
      encoding: 'utf8',
    }),
  );
try {
  console.log('Qualifying Community', revision);
  execFileSync('tar', ['-xf', '-'], { cwd, input: archive });
  for (const file of [
    'package.json',
    'yarn.lock',
    '.yarnrc.yml',
    'nx.json',
    '.gitignore',
    '.node-version',
    '.oxlintrc.json',
    '.oxfmtrc.json',
    'tsconfig.json',
    'tsconfig.base.json',
    'rust-toolchain.toml',
    'tools/workspace',
  ]) {
    cpSync(file, join(cwd, file), { recursive: true });
  }
  const lock = read('Cargo.lock');
  // Only activate membership. Any other difference in the source profile needs review.
  const manifest = readFileSync('Cargo.toml', 'utf8').replace(
    'members = []',
    `members = ["${pkg}/rust", "${pkg}/bindings/napi"]\ndefault-members = ["${pkg}/rust"]`,
  );
  assert.equal(manifest, read('Cargo.toml'));
  run('install', '--mode=skip-build');
  run('nx', 'sync');
  run('nx', 'sync:check');
  run('nx', 'run', 'workspace-checks:test', '--output-style=static');
  // The committed Core manifests retain their own native producers. Inferred
  // compilation must never substitute for their staged release artifacts.
  for (const [file, expected] of [
    [pkg + '/rust/src/lib.rs', [core, napi, rust]],
    [pkg + '/bindings/napi/build.rs', [core, napi]],
    [pkg + '/src/index.ts', [core]],
    ['Cargo.lock', [core, napi, rust]],
    ['Cargo.toml', [core, napi, rust]],
    ['rust-toolchain.toml', [core, napi, rust]],
  ]) {
    assert.deepEqual(
      affected(file)
        .filter((name) => name !== 'workspace-checks')
        .sort(),
      expected,
      file,
    );
  }
  run('nx', 'run', core + ':pack-native-candidate', '--graph=tasks.json');
  const { dependencies } = JSON.parse(read('tasks.json')).tasks;
  const needs = (id) => dependencies[id].map((edge) => edge.id).sort();
  assert.deepEqual(needs(core + ':pack-native-candidate'), [
    napi + ':cargo-build',
    core + ':build',
  ]);
  assert.deepEqual(needs(napi + ':cargo-build'), [rust + ':cargo-build']);
  run(
    'nx',
    'run-many',
    '-p',
    [core, napi, rust].join(','),
    '-t',
    'build',
    'lint',
    'test',
    'typecheck',
    'cargo-check',
    'cargo-build-release',
    'cargo-package',
    'cargo-test',
    'cargo-format',
    'cargo-lint',
    'test-native-binding',
    'pack-native-candidate',
    '--parallel=3',
    '--output-style=static',
  );
  assert.equal(read('Cargo.lock'), lock);
} finally {
  rmSync(cwd, { recursive: true, force: true });
}
