import { readCachedProjectGraph, readJsonFile, workspaceRoot } from '@nx/devkit';
import { readFileMapCache } from '@nx/devkit/internal';
import { findNpmDependencies } from '@nx/js/internal';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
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
  for (const name of [
    'test-release',
    'qualify-parity',
    'test-invalidation',
    'preview-release',
    'verify-community-history',
    'verify-registries',
    'inspect-release',
    'rehearse-release',
    'review-release',
    'verify-release-review',
    'verify-release-ci',
    'verify-release-tags',
    'verify-release-controls',
    'verify-release-approvals',
  ])
    assert.equal(targets?.[name]?.cache, false, name);
  for (const project of Object.values(graph.nodes))
    assert.equal(project.data.targets?.['nx-release-publish'], undefined, project.name);
  assert.deepEqual(config.release.projects, []);
  assert.equal(config.release.version.adjustSemverBumpsForZeroMajorVersion, true);
});

function checkCommit(message: string, push = false) {
  // GitHub's default merge commit puts the PR title below a generated subject.
  const header = push
    ? message.replace(/^Merge pull request #\d+ from \S+\r?\n\r?\n/, '')
    : message;
  const parsed = /^([a-z]+)(?:\(([^()\n]+)\))?(!)?: \S/.exec(header);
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
  const merge = 'Merge pull request #11 from anarchitects:docs/4-community-baseline\n\n';
  checkCommit(merge + 'docs: pin Community baseline', true);
  assert.throws(() => checkCommit(merge + 'missing type', true));
  assert.throws(() => checkCommit(merge + 'docs: pin Community baseline'));
  if (process.env.PR_TITLE !== undefined)
    checkCommit(process.env.PR_TITLE, process.env.GITHUB_EVENT_NAME === 'push');
});

test('Cargo membership agrees with the Nx graph and the Core package contract', () => {
  const metadata = JSON.parse(
    execFileSync('cargo', ['metadata', '--format-version', '1', '--no-deps', '--frozen'], {
      encoding: 'utf8',
    }),
  );
  assert.equal(metadata.workspace_members.length, 2);
  assert.deepEqual(metadata.workspace_default_members, [
    metadata.packages.find((p: { name: string }) => p.name === 'anarchitects-governance-core').id,
  ]);
  for (const [name, version] of [
    ['anarchitects-governance-core', '0.0.1'],
    ['anarchitects-governance-core-napi', '0.0.0'],
  ]) {
    const member = metadata.packages.find((p: { name: string }) => p.name === name);
    assert.equal(member.version, version);
    assert.equal(member.license, 'Apache-2.0');
    assert.deepEqual(member.publish, []);
    if (name === 'anarchitects-governance-core')
      assert.equal(member.repository, 'https://github.com/anarchitects/anarchitecture-governance');
  }
  const owner = graph.nodes[core];
  assert.equal(owner.data.root, root);
  assert.ok(owner.data.metadata?.js?.isInPackageManagerWorkspaces);
  for (const name of [
    'build',
    'typecheck',
    'test',
    'test-native-binding',
    'pack-native-candidate',
    'pack-portable-candidate',
    'test-portable-candidate',
  ]) {
    assert.ok(owner.data.targets?.[name], name);
  }
  assert.equal(owner.data.targets?.lint.executor, '@nx/oxlint:lint');
  assert.deepEqual(owner.data.targets?.build.outputs, ['{projectRoot}/dist']);
  for (const output of owner.data.targets?.typecheck.outputs ?? [])
    assert.ok(
      !output.startsWith('{projectRoot}/dist/'),
      'Only build may write the npm distribution',
    );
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
      else assert.equal(action, 'build');
    }
    assert.deepEqual(project.targets?.['cargo-build'].outputs, ['{projectRoot}/dist/native']);
  }
  assert.deepEqual(graph.nodes[rust].data.targets?.['test-cargo-candidate'].dependsOn, [
    'cargo-package',
  ]);
  const local = (name: string) =>
    graph.dependencies[name].map((edge) => edge.target).filter((dep) => graph.nodes[dep]);
  assert.deepEqual(local(core), [napi]);
  assert.deepEqual(local(napi), [rust]);
  assert.deepEqual(local(rust), []);

  // Oxlint does not parse package.json. Use the same Nx resolver as dependency-checks.
  // Core currently has no npm runtime dependencies, declared or inferred.
  const pkg = readJsonFile(root + '/package.json');
  assert.equal(pkg.name, '@anarchitects/governance-core');
  assert.equal(pkg.version, '0.4.5');
  assert.equal(pkg.license, 'Apache-2.0');
  assert.equal(readJsonFile('package.json').license, 'Apache-2.0');
  assert.equal(pkg.private, true);
  assert.equal(
    pkg.repository.url,
    'git+https://github.com/anarchitects/anarchitecture-governance.git',
  );
  assert.equal(pkg.repository.directory, root);
  assert.equal(pkg.bugs.url, 'https://github.com/anarchitects/anarchitecture-community/issues');
  assert.deepEqual(pkg.exports, {
    './package.json': './package.json',
    '.': { types: './dist/index.d.ts', import: './dist/index.js', default: './dist/index.js' },
  });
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

// Preserve the Core-only rules from Community's family validator.
test('Core keeps the canonical model independent of integrations and workspace configuration', () => {
  const sources = readFileMapCache()?.fileMap.projectFileMap[core].filter(
    ({ file }) =>
      file.startsWith(root + '/src/') && file.endsWith('.ts') && !file.endsWith('.spec.ts'),
  );
  assert.ok(sources?.length);
  for (const { file } of sources) {
    const source = readFileSync(file, 'utf8');
    for (const forbidden of [
      /['"](?:@anarchitects\/governance-|@nx\/|nx['"])/,
      /anarchitecture-plugins|tsconfig(?:\.base)?\.json/,
      /GovernanceProject|GovernanceDependency|GovernanceCompatibilityWorkspace/,
      /workspace\.(?:projects|dependencies)|Violation\.project/,
      /\b(?:projectId|targetProjectId|relatedProjectIds|affectedProjects|projectOverrides|ProjectNameConventionOptions|ProjectRootConventionOptions)\b/,
    ])
      assert.doesNotMatch(source, forbidden, file);
  }
});
