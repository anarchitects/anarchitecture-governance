import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const pkg = 'packages/governance/core';
const core = 'governance-core';
const rust = core + '-rust';
const napi = core + '-napi';
const host = 'governance-cli';
const cli = 'governance-cli-rust';
const dbt = 'governance-dbt-rust';
const python = 'governance-host-dbt';
const runtime = 'governance-runtime-rust';
const architecture = 'governance-architecture-rust';
const bitol = 'governance-bitol-rust';
const rustConsumers = [architecture, bitol, host, cli, core, napi, rust, dbt, python, runtime];
const scratch = mkdtempSync(join(tmpdir(), 'governance-workspace-'));
const read = (file) => readFileSync(file, 'utf8');
// Never reuse the outer task's Nx execution identity or daemon.
const env = Object.fromEntries(
  Object.entries(process.env).filter(
    ([key]) => !key.startsWith('NX_') || key === 'NX_ISOLATE_PLUGINS',
  ),
);
Object.assign(env, {
  NX_DISABLE_REMOTE_CACHE: 'true',
  NX_DAEMON: 'false',
  NX_NO_CLOUD: 'true',
  NX_ANALYTICS: 'false',
  YARN_ENABLE_NETWORK: 'false',
  npm_config_cache: join(scratch, 'npm'),
  npm_config_offline: 'true',
  CARGO_NET_OFFLINE: 'true',
});
if (process.env.CORE_PARITY_FRESH === '1') env.NX_SKIP_NX_CACHE = 'true';
delete env.PR_TITLE;
const run = (...args) => execFileSync('yarn', args, { env, stdio: 'inherit' });
const affected = (file) =>
  JSON.parse(
    execFileSync('yarn', ['nx', 'show', 'projects', '--affected', '--files=' + file, '--json'], {
      env,
      encoding: 'utf8',
    }),
  );
try {
  const lock = read('Cargo.lock');
  run('nx', 'sync:check');
  run('nx', 'run', 'workspace-checks:test', '--output-style=static');
  for (const [file, expected] of [
    [pkg + '/rust/src/lib.rs', rustConsumers],
    ['packages/governance/cli-js/src/index.ts', [host]],
    ['packages/governance/cli/src/main.rs', [cli]],
    ['packages/governance/runtime/src/lib.rs', [cli, python, runtime]],
    ['packages/governance/architecture/src/lib.rs', [architecture]],
    ['packages/governance/bitol/tests/fixtures/contract.json', [bitol]],
    ['packages/governance/dbt/src/adapter/mod.rs', [dbt, python]],
    ['packages/governance/host-dbt/src/anarchitecture_dbt_governance/cli.py', [python]],
    [pkg + '/bindings/napi/build.rs', [host, core, napi]],
    [pkg + '/src/index.ts', [host, core]],
    [pkg + '/tests/conformance/v1/cases.json', rustConsumers],
    ['tools/governance-cargo/portable-entry.mjs', [host, core]],
    ['tools/governance-cargo/run.py', rustConsumers],
    ['tools/governance-cargo/nx-rust.cjs', rustConsumers],
    ['Cargo.lock', rustConsumers],
    ['Cargo.toml', rustConsumers],
    ['rust-toolchain.toml', rustConsumers],
  ]) {
    assert.deepEqual(
      affected(file)
        .filter((name) => name !== 'workspace-checks')
        .sort(),
      expected,
      file,
    );
  }
  const graph = join(scratch, 'tasks.json');
  // Graph construction must not try to use a task-only compiler wrapper.
  execFileSync('yarn', ['nx', 'run', core + ':test-portable-candidate', '--graph=' + graph], {
    env: {
      ...env,
      NX_WORKSPACE_DATA_DIRECTORY: join(scratch, 'graph'),
      RUSTC_WRAPPER: join(scratch, 'missing-wrapper'),
    },
    stdio: 'inherit',
  });
  const { dependencies } = JSON.parse(read(graph)).tasks;
  const needs = (id) => dependencies[id].map((edge) => edge.id).sort();
  assert.deepEqual(needs(core + ':test-portable-candidate'), [core + ':pack-portable-candidate']);
  assert.deepEqual(needs(core + ':pack-portable-candidate'), [
    napi + ':node-prepare',
    napi + ':wasm-prepare',
    core + ':build',
  ]);
  assert.deepEqual(needs(napi + ':node-prepare'), [napi + ':cargo-build']);
  for (const project of [rust, napi]) {
    const build = project + ':cargo-build';
    assert.deepEqual(needs(build), [build + '-compile']);
    assert.deepEqual(needs(build + '-compile'), [build + '-check']);
    assert.deepEqual(needs(build + '-check'), project === rust ? [] : [rust + ':cargo-build']);
  }
  assert.deepEqual(needs(napi + ':wasm-prepare'), [napi + ':wasm-build']);
  assert.deepEqual(needs(napi + ':wasm-build'), [rust + ':cargo-build']);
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
    'test-native-crate',
    'cargo-format',
    'cargo-lint',
    'test-native-binding',
    'pack-native-candidate',
    'test-portable-candidate',
    'test-cargo-candidate',
    '--parallel=3',
    '--output-style=static',
  );
  assert.equal(read('Cargo.lock'), lock);
} finally {
  rmSync(scratch, { recursive: true, force: true });
}
