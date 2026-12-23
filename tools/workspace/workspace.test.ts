import { readCachedProjectGraph, readJsonFile, workspaceRoot } from '@nx/devkit';
import { readFileMapCache } from '@nx/devkit/internal';
import { findNpmDependencies } from '@nx/js/internal';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { createRequire } from 'node:module';
import { test } from 'node:test';

const graph = readCachedProjectGraph();
const config = readJsonFile('nx.json');
const core = 'governance-core';
const rust = core + '-rust';
const napi = core + '-napi';
const root = 'packages/governance/core';

test('workspace verification cannot succeed with missing tasks or split Nx runtimes', () => {
  const targets = graph.nodes['workspace-checks'].data.targets;
  for (const name of ['build', 'test', 'typecheck', 'lint', 'format'])
    assert.ok(targets?.[name], name);
  assert.equal(targets?.lint.executor, '@nx/oxlint:lint');
  const plugins = config.plugins.map((entry: { plugin: string }) => entry.plugin);
  assert.equal(plugins[0], '@anarchitects/nx-rust');
  assert.equal(new Set(plugins).size, plugins.length);
  for (const name of [
    '@nx/devkit',
    '@nx/js',
    '@nx/oxlint',
    '@nx/vite',
    '@nx/vitest',
    '@anarchitects/nx-rust',
  ]) {
    const fromPlugin = createRequire(require.resolve(name + '/package.json'));
    assert.equal(fromPlugin.resolve('nx/package.json'), require.resolve('nx/package.json'));
  }
  assert.deepEqual(config.release.projects, []);
  assert.equal(config.release.version.adjustSemverBumpsForZeroMajorVersion, true);
});

function checkCommit(message: string) {
  const parsed = /^([a-z]+)(?:\(([^()\n]+)\))?(!)?: \S/.exec(message);
  assert.ok(parsed, 'Expected a Conventional Commit header');
  const [, type, scope] = parsed;
  assert.ok(Object.hasOwn(config.release.conventionalCommits.types, type), 'Unknown commit type');
  if (scope) assert.ok(Object.hasOwn(graph.nodes, scope), 'Use the exact Nx project name');
  // No new distributable is being initialized. Both Core lines are already released.
  assert.notEqual(type, 'init', 'No unreleased packages in scope');
}

test('Conventional Commit scopes use the resolved graph', () => {
  checkCommit('build: update toolchain');
  checkCommit('test(workspace-checks): exercise graph');
  for (const header of ['fix(core-directory): bad scope', 'other: unknown', 'init: reset Core']) {
    assert.throws(() => checkCommit(header));
  }
  if (process.env.PR_TITLE !== undefined) checkCommit(process.env.PR_TITLE);
});

test('Cargo membership agrees with the Nx graph and the Core package contract', () => {
  const metadata = JSON.parse(
    execFileSync('cargo', ['metadata', '--format-version', '1', '--no-deps', '--frozen'], {
      encoding: 'utf8',
    }),
  );
  if (!existsSync(root)) {
    assert.deepEqual(metadata.workspace_members, []);
    for (const name of [core, rust, napi]) assert.equal(graph.nodes[name], undefined);
    return;
  }
  assert.equal(metadata.workspace_members.length, 2);
  assert.deepEqual(metadata.workspace_default_members, [
    metadata.packages.find((p: { name: string }) => p.name === 'anarchitects-governance-core').id,
  ]);
  const owner = graph.nodes[core];
  assert.equal(owner.data.root, root);
  assert.ok(owner.data.metadata?.js?.isInPackageManagerWorkspaces);
  for (const name of [
    'build',
    'typecheck',
    'test',
    'test-native-binding',
    'pack-native-candidate',
  ]) {
    assert.ok(owner.data.targets?.[name], name);
  }
  assert.equal(owner.data.targets?.lint.executor, '@nx/oxlint:lint');
  for (const [name, path] of [
    [rust, 'rust'],
    [napi, 'bindings/napi'],
  ]) {
    const project = graph.nodes[name].data;
    assert.equal(project.root, root + '/' + path);
    for (const action of ['build', 'build-release', 'check', 'lint', 'format', 'test']) {
      const target = project.targets?.['cargo-' + action];
      assert.ok(target, name + ' cargo-' + action);
      if (target.executor === '@anarchitects/nx-rust:cargo') assert.equal(target.cache, false);
      else assert.ok(['build', 'test'].includes(action));
    }
    assert.deepEqual(project.targets?.['cargo-build'].outputs, ['{projectRoot}/dist/native']);
  }
  const local = (name: string) =>
    graph.dependencies[name].map((edge) => edge.target).filter((dep) => graph.nodes[dep]);
  assert.deepEqual(local(core), [napi]);
  assert.deepEqual(local(napi), [rust]);
  assert.deepEqual(local(rust), []);

  // Oxlint does not parse package.json. Use the same Nx resolver as dependency-checks.
  // Core currently has no npm runtime dependencies, declared or inferred.
  const pkg = readJsonFile(root + '/package.json');
  assert.equal(pkg.name, '@anarchitects/governance-core');
  assert.deepEqual(
    { ...pkg.dependencies, ...pkg.optionalDependencies, ...pkg.peerDependencies },
    {},
  );
  const files = readFileMapCache()?.fileMap.projectFileMap;
  assert.ok(files?.[core]?.length);
  assert.deepEqual(
    findNpmDependencies(workspaceRoot, owner, graph, files, 'build', {
      ignoredFiles: ['{projectRoot}/vite.config.mts'],
    }),
    {},
  );
});
