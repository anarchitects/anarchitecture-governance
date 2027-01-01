import { readCachedProjectGraph, readJsonFile, workspaceRoot } from '@nx/devkit';
import { readFileMapCache } from '@nx/devkit/internal';
import { findNpmDependencies } from '@nx/js/internal';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join } from 'node:path';
import { test } from 'node:test';

const graph = readCachedProjectGraph();
const config = readJsonFile('nx.json');
const core = 'governance-core';
const rust = core + '-rust';
const napi = core + '-napi';
const cli = 'governance-cli-rust';
const architecture = 'governance-architecture-rust';
const bitol = 'governance-bitol-rust';
const dbt = 'governance-dbt-rust';
const runtime = 'governance-runtime-rust';
const python = 'governance-host-dbt';
const root = 'packages/governance/core';

test('workspace verification cannot succeed with missing tasks or split Nx runtimes', () => {
  const targets = graph.nodes['workspace-checks'].data.targets;
  for (const name of ['build', 'test', 'typecheck', 'lint', 'format'])
    assert.ok(targets?.[name], name);
  assert.equal(targets?.lint.executor, '@nx/oxlint:lint');
  const plugins = config.plugins.map((entry: { plugin: string }) => entry.plugin);
  assert.equal(plugins[0], './tools/governance-cargo/nx-rust.cjs');
  assert.equal(new Set(plugins).size, plugins.length);
  for (const name of [
    '@nx/devkit',
    '@nx/js',
    '@nx/oxlint',
    '@nx/vite',
    '@nx/vitest',
    '@anarchitects/nx-rust',
    '@nxlv/python',
  ]) {
    const fromPlugin = createRequire(require.resolve(name + '/package.json'));
    assert.equal(fromPlugin.resolve('nx/package.json'), require.resolve('nx/package.json'));
  }
  for (const name of [
    'test-release',
    'qualify-parity',
    'test-invalidation',
    'test-rvb',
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
  assert.notEqual(type, 'init', 'All current public packages have shipped');
}

test('Conventional Commit scopes use the resolved graph', () => {
  checkCommit('build: update toolchain');
  checkCommit('test(workspace-checks): exercise graph');
  checkCommit('feat(governance-cli-rust): render results');
  checkCommit('feat(governance-runtime-rust): share native composition');
  checkCommit('feat(governance-host-dbt): embed runtime');
  checkCommit('fix(governance-dbt-rust): normalize dbt artifacts');
  for (const header of [
    'fix(core-directory): bad scope',
    'other: unknown',
    'init: reset Core',
    'init(governance-runtime-rust): reset runtime',
    'init(governance-core-rust): reset Core',
    'init(governance-cli-rust): reset native CLI',
    'init(governance-cli): reset npm CLI',
    'init(governance-dbt-rust): reset dbt',
    'init(governance-dbt-rust)!: break dbt',
    'init(governance-dbt-rust): dbt\n\nBREAKING CHANGE: reset',
  ]) {
    assert.throws(() => checkCommit(header));
  }
  const merge = 'Merge pull request #11 from anarchitects:docs/4-community-baseline\n\n';
  checkCommit(merge + 'docs: pin Community baseline', true);
  assert.throws(() => checkCommit(merge + 'missing type', true));
  assert.throws(() => checkCommit(merge + 'docs: pin Community baseline'));
  if (process.env.PR_TITLE !== undefined)
    checkCommit(process.env.PR_TITLE, process.env.GITHUB_EVENT_NAME === 'push');
});

test('only protected main verification can use the Nx Cloud write token', () => {
  const { parse } = createRequire(require.resolve('nx/package.json'))('yaml');
  const push = parse(readFileSync('.github/workflows/ci.yml', 'utf8'));
  const pr = parse(readFileSync('.github/workflows/ci-pr.yml', 'utf8'));
  const setup = readFileSync('.github/actions/ci-setup/action.yml', 'utf8');
  assert.deepEqual(push.on, { push: { branches: ['main'] } });
  assert.deepEqual(Object.keys(pr.on), ['pull_request']);
  assert.equal(pr.jobs.main.environment, undefined);
  assert.doesNotMatch(JSON.stringify(pr) + setup, /secrets\.|NX_CLOUD_ACCESS_TOKEN/);
  for (const workflow of [pr, push]) {
    assert.deepEqual(Object.keys(workflow.jobs), ['main']);
    const { env, steps } = workflow.jobs.main;
    assert.equal(env.NX_COMMIT_SHA, '${{ github.sha }}');
    assert.equal(env.NX_NO_CLOUD, 'true');
    assert.equal(env.NX_DISABLE_REMOTE_CACHE, 'true');
    assert.equal(steps[1].uses, './.github/actions/ci-setup');
    assert.equal(steps.at(-2).run, 'yarn nx run workspace-checks:test');
    assert.equal(steps.at(-1).name, 'Verify the affected projects or the full workspace');
  }
  assert.equal(push.jobs.main.environment.name, 'nx-cloud-main');
  const verify = push.jobs.main.steps.at(-1);
  assert.equal(JSON.stringify(push).match(/secrets\.NX_CLOUD_ACCESS_TOKEN/g)?.length, 1);
  assert.match(
    verify.env.NX_CLOUD_ACCESS_TOKEN,
    /github\.ref_protected && secrets\.NX_CLOUD_ACCESS_TOKEN/,
  );
  // Exercise the real shell with a stub so neither path contacts Nx Cloud.
  for (const token of ['', 'synthetic']) {
    const output = execFileSync(
      'bash',
      ['-ec', 'yarn() { echo "$NX_NO_CLOUD/$NX_DISABLE_REMOTE_CACHE $*"; }\n' + verify.run],
      { env: { ...push.jobs.main.env, NX_CLOUD_ACCESS_TOKEN: token }, encoding: 'utf8' },
    );
    assert.equal(
      output.trim().split('\n').at(-1),
      (token ? '/' : 'true/true') +
        ' nx run-many -t lint test build typecheck --exclude=workspace-checks',
    );
  }
});

test('Cargo membership agrees with the Nx graph and the Core package contract', () => {
  const metadata = JSON.parse(
    execFileSync('cargo', ['metadata', '--format-version', '1', '--no-deps', '--frozen'], {
      encoding: 'utf8',
    }),
  );
  assert.equal(metadata.workspace_members.length, 8);
  assert.deepEqual(metadata.workspace_default_members, [
    metadata.packages.find((p: { name: string }) => p.name === 'anarchitects-governance-core').id,
  ]);
  for (const [name, version] of [
    ['anarchitects-governance-architecture', '0.0.0'],
    ['anarchitects-governance-bitol', '0.0.1'],
    ['anarchitects-governance-core', '0.0.3'],
    ['anarchitects-governance-cli', '0.0.4'],
    ['anarchitects-governance-dbt', '0.0.2'],
    ['anarchitects-governance-runtime', '0.0.2'],
    ['anarchitects-governance-host-dbt', '0.0.11'],
    ['anarchitects-governance-core-napi', '0.0.0'],
  ]) {
    const member = metadata.packages.find((p: { name: string }) => p.name === name);
    assert.equal(member.version, version);
    assert.equal(member.license, 'Apache-2.0');
    assert.deepEqual(
      member.publish,
      [
        'anarchitects-governance-bitol',
        'anarchitects-governance-cli',
        'anarchitects-governance-core',
        'anarchitects-governance-runtime',
        'anarchitects-governance-dbt',
      ].includes(name)
        ? ['crates-io']
        : [],
    );
    if (
      [
        'anarchitects-governance-cli',
        'anarchitects-governance-architecture',
        'anarchitects-governance-bitol',
        'anarchitects-governance-runtime',
        'anarchitects-governance-dbt',
      ].includes(name)
    ) {
      const dependency = member.dependencies.find(
        (dep: { name: string }) => dep.name === 'anarchitects-governance-core',
      );
      assert.equal(dependency.req, '=0.0.3');
      assert.equal(dependency.path, join(workspaceRoot, graph.nodes[rust].data.root));
    }
    if (name === 'anarchitects-governance-cli') {
      const shared = member.dependencies.find(
        (dep: { name: string }) => dep.name === 'anarchitects-governance-runtime',
      );
      assert.equal(shared.req, '=0.0.2');
      assert.equal(shared.path, join(workspaceRoot, graph.nodes[runtime].data.root));
    }
    if (name !== 'anarchitects-governance-core-napi')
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
    for (const action of ['check', 'lint', 'format', 'test']) {
      const target = project.targets?.['cargo-' + action];
      assert.equal(target?.executor, '@anarchitects/nx-rust:cargo');
      assert.equal(target?.cache, false);
    }
    const build = project.targets?.['cargo-build'];
    const compile = project.targets?.['cargo-build-compile'];
    const check = project.targets?.['cargo-build-check'];
    const output = '{workspaceRoot}/' + project.root + '/dist/native';
    assert.deepEqual(
      (check ?? build)?.dependsOn,
      name === napi ? [{ projects: [rust], target: 'cargo-build' }] : [],
    );
    assert.equal(build?.cache, false);
    assert.deepEqual(build?.outputs, [output]);
    assert.deepEqual((compile ?? build)?.options, { features: [], noDefaultFeatures: true });
    if (compile) {
      assert.deepEqual(build?.dependsOn, ['cargo-build-compile']);
      assert.deepEqual(compile.dependsOn, ['cargo-build-check']);
      assert.equal(build?.executor, '@anarchitects/nx-rust:stage');
      assert.equal(check?.cache, false);
      assert.deepEqual(check?.outputs, [output + '-inputs']);
      assert.equal(compile.executor, '@anarchitects/nx-rust:cargo');
      assert.equal(compile.cache, process.platform === 'darwin' && process.arch === 'arm64');
      assert.deepEqual(compile.outputs, [output + '-compiled']);
    } else {
      assert.equal(check, undefined);
      assert.equal(build?.executor, '@anarchitects/nx-rust:cargo');
      if (name === napi && process.platform === 'darwin' && process.arch === 'arm64') {
        assert.equal(build?.defaultConfiguration, 'fresh');
      }
    }
  }
  assert.deepEqual(graph.nodes[rust].data.targets?.['test-cargo-candidate'].dependsOn, [
    'cargo-package',
  ]);
  const local = (name: string) =>
    graph.dependencies[name].map((edge) => edge.target).filter((dep) => graph.nodes[dep]);
  assert.deepEqual(local(core), [napi]);
  assert.deepEqual(local(napi), [rust]);
  const binding = graph.nodes[napi].data;
  assert.ok(binding.metadata?.nxRust);
  const { nodeApi, wasm } = binding.metadata.nxRust;
  assert.equal(nodeApi.semantic.project, rust);
  assert.equal(nodeApi.distribution.project, core);
  assert.deepEqual(wasm.semantic, nodeApi.semantic);
  assert.deepEqual(wasm.distribution, nodeApi.distribution);
  const targets = binding.targets;
  assert.deepEqual(targets?.['node-prepare'].dependsOn, ['cargo-build']);
  assert.deepEqual(targets?.['wasm-prepare'].dependsOn, ['wasm-build']);
  assert.equal(targets?.['wasm-build'].executor, '@anarchitects/nx-rust:cargo');
  assert.equal(targets?.['wasm-build'].cache, false);
  assert.deepEqual(targets?.['wasm-build'].outputs, ['{workspaceRoot}/dist/governance-core-wasm']);
  assert.deepEqual(local(rust), []);
  assert.deepEqual(local(cli).sort(), [rust, runtime]);
  assert.deepEqual(local(runtime), [rust]);
  assert.deepEqual(local(python).sort(), [dbt, runtime]);
  for (const target of ['build', 'lint', 'test', 'sync', 'lock', 'format']) {
    assert.ok(
      graph.nodes[python].data.targets?.[target]?.executor?.startsWith('@nxlv/python:'),
      target,
    );
  }
  assert.deepEqual(local(architecture), [rust]);
  assert.deepEqual(local(bitol), [rust]);
  assert.deepEqual(local(dbt), [rust]);
  const integration = graph.nodes[dbt].data;
  assert.equal(integration.root, 'packages/governance/dbt');
  assert.equal(integration.projectType, 'library');
  assert.equal(graph.nodes[cli].data.root, 'packages/governance/cli');
  assert.equal(config.release.conventionalCommits.types.init.semverBump, 'none');

  // Oxlint does not parse package.json. Use the same Nx resolver as dependency-checks.
  // Core currently has no npm runtime dependencies, declared or inferred.
  const pkg = readJsonFile(root + '/package.json');
  assert.equal(pkg.name, '@anarchitects/governance-core');
  assert.equal(pkg.version, '0.4.7');
  const npmHost = readJsonFile('packages/governance/cli-js/package.json');
  assert.equal(npmHost.version, '0.6.6');
  assert.equal(npmHost.dependencies[pkg.name], '^' + pkg.version);
  assert.equal(npmHost.private, true);
  assert.equal(pkg.license, 'Apache-2.0');
  assert.equal(readJsonFile('package.json').license, 'Apache-2.0');
  assert.equal(pkg.private, true);
  assert.equal(
    pkg.repository.url,
    'git+https://github.com/anarchitects/anarchitecture-governance.git',
  );
  assert.equal(pkg.repository.directory, root);
  assert.equal(pkg.bugs.url, 'https://github.com/anarchitects/anarchitecture-governance/issues');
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

test('Rust development tasks stay independent of Apple SDK staging', () => {
  function inferred(project: string, name: string) {
    const target = graph.nodes[project].data.targets?.[name];
    assert.ok(target, `${project}:${name}`);
    assert.equal(target.executor, '@anarchitects/nx-rust:cargo');
    assert.equal(target.cache, false);
    return target;
  }

  const coreBuild = { projects: [rust], target: 'cargo-build-dev' };
  const runtimeBuild = { projects: [runtime], target: 'cargo-build' };
  assert.deepEqual(inferred(rust, 'cargo-build-dev').dependsOn, []);
  assert.deepEqual(inferred(runtime, 'cargo-build').dependsOn, [coreBuild]);
  for (const name of ['cargo-test-modeling', 'cargo-lint-modeling']) {
    assert.deepEqual(inferred(architecture, name).options?.features, ['modeling']);
  }
  for (const project of [cli, runtime, dbt, bitol]) {
    for (const action of ['build-release', 'check', 'lint', 'format'])
      inferred(project, 'cargo-' + action);
    assert.deepEqual(
      inferred(project, 'cargo-test').dependsOn,
      project === cli ? [coreBuild, runtimeBuild] : [coreBuild],
    );
    assert.deepEqual(graph.nodes[project].data.targets?.test.dependsOn, [
      'cargo-test',
      'cargo-format',
      'cargo-lint',
    ]);
  }

  // The CLI parity checks and Python host consume binaries from target/debug.
  for (const [project, crate] of [
    [cli, 'cli'],
    [dbt, 'dbt'],
  ]) {
    const build = graph.nodes[project].data.targets?.['cargo-build'];
    assert.equal(
      build?.options?.command,
      `cargo build --frozen -p anarchitects-governance-${crate}`,
    );
    assert.equal(build?.cache, false);
    assert.deepEqual(build?.dependsOn ?? [], []);
  }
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

test('npm prepares the pair without credentials and publishes one signed package on latest', () => {
  const { parse } = createRequire(require.resolve('nx/package.json'))('yaml');
  const workflow = parse(readFileSync('.github/workflows/publish-npm.yml', 'utf8'));
  assert.deepEqual(Object.keys(workflow.on), ['workflow_dispatch']);
  const { operation } = workflow.on.workflow_dispatch.inputs;
  assert.deepEqual(operation.options, ['prepare', 'publish-core', 'publish-cli']);
  assert.equal(operation.default, 'prepare');
  assert.deepEqual(workflow.permissions, { contents: 'read', actions: 'read' });
  assert.deepEqual(workflow.concurrency, {
    group: 'governance-npm-release',
    'cancel-in-progress': false,
  });
  const { prepare, 'check-tag': gate, publish, verify } = workflow.jobs;
  assert.match(prepare.if, /^inputs.operation == 'prepare'/);
  assert.equal(prepare['runs-on'], 'macos-15');
  assert.match(gate.if, /publish-core.*publish-cli/);
  assert.equal(publish.needs, 'check-tag');
  assert.equal(publish.environment, 'npm-release');
  assert.deepEqual(publish.permissions, { contents: 'read', actions: 'read', 'id-token': 'write' });
  assert.deepEqual(verify.needs, ['check-tag', 'publish']);
  for (const job of [prepare, gate, publish]) {
    assert.match(job.if, /github.ref == 'refs\/heads\/main' && github.ref_protected/);
    assert.match(job.if, /github.actor_id == '5003361'/);
    assert.match(job.if, /github.run_attempt == 1/);
  }
  for (const job of Object.values(workflow.jobs) as (typeof publish)[]) {
    if (job !== publish) {
      assert.equal(job.permissions, undefined);
      assert.equal(job.environment, undefined);
    }
    for (const step of job.steps) {
      if (step.uses) assert.match(step.uses, /@[a-f0-9]{40}$/);
      if (step.run && job !== publish) assert.doesNotMatch(step.run, /nx release publish/);
    }
  }
  const tag = gate.steps.at(-1).run;
  assert.match(tag, /VALIDSIG 4CB58E81A63C37FC933C578B53A258C0E458B590/);
  assert.match(tag, /cmp signed.txt reviewed\/release.txt/);
  assert.match(tag, /npm.mjs check/);
  assert.equal(publish.steps[2].with['run-id'], '${{ needs.check-tag.outputs.run }}');
  assert.match(publish.steps.at(-2).run, /--restore-npm/);
  const upload = publish.steps.at(-1);
  assert.equal(upload.env.npm_config_ignore_scripts, 'true');
  assert.equal(upload.env.npm_config_provenance, 'true');
  assert.match(upload.run, /nx release publish -p "governance-\$UNIT".*--tag=latest/);
  assert.doesNotMatch(upload.run, /--first-release|--tag=next|npm publish/);
  assert.match(verify.steps.at(-1).run, /npm.mjs verify[\s\S]*check-npm.mjs/);
});

test('Host publication is manual and only the protected upload can request OIDC', () => {
  const { parse } = createRequire(require.resolve('nx/package.json'))('yaml');
  const workflow = parse(readFileSync('.github/workflows/publish-host.yml', 'utf8'));
  assert.deepEqual(Object.keys(workflow.on), ['workflow_dispatch']);
  const inputs = workflow.on.workflow_dispatch.inputs;
  assert.equal(inputs.publish.default, false);
  assert.deepEqual(inputs.host.options, ['agov', 'python']);
  assert.deepEqual(workflow.permissions, { contents: 'read', actions: 'read' });
  const { source, publish } = workflow.jobs;
  assert.match(source.if, /github.ref == 'refs\/heads\/main' && github.ref_protected/);
  assert.match(publish.if, /^inputs.publish && github.run_attempt == 1/);
  assert.deepEqual(publish.needs, ['source', 'review']);
  assert.equal(
    publish.environment,
    "${{ inputs.host == 'agov' && 'cargo-release' || 'pypi-release' }}",
  );
  assert.deepEqual(publish.permissions, { contents: 'read', 'id-token': 'write' });
  for (const name of Object.keys(workflow.jobs)) {
    const job = workflow.jobs[name];
    if (name !== 'publish') {
      assert.equal(job.permissions, undefined);
      assert.equal(job.environment, undefined);
    }
    for (const step of job.steps) {
      if (step.uses) assert.match(step.uses, /@[a-f0-9]{40}$/);
    }
  }
});

test('crates.io review requires the signed tag and candidate for the selected package', () => {
  const { parse } = createRequire(require.resolve('nx/package.json'))('yaml');
  const workflow = parse(readFileSync('.github/workflows/publish-crates.yml', 'utf8'));
  assert.deepEqual(Object.keys(workflow.on), ['workflow_dispatch']);
  const inputs = workflow.on.workflow_dispatch.inputs;
  assert.deepEqual(Object.keys(inputs), ['crate', 'publish']);
  assert.equal(inputs.crate.type, 'choice');
  assert.equal(inputs.crate.required, true);
  assert.deepEqual(inputs.crate.options, ['core', 'runtime', 'dbt', 'bitol']);
  assert.equal(inputs.publish.type, 'boolean');
  assert.equal(inputs.publish.default, false);
  assert.deepEqual(workflow.permissions, { contents: 'read', actions: 'read' });
  assert.equal(workflow.env.CRATE, 'anarchitects-governance-${{ inputs.crate }}');
  assert.equal(workflow.env.PROJECT, 'governance-${{ inputs.crate }}-rust');
  assert.equal(workflow.env.ARTIFACT, '${{ inputs.crate }}-candidate');
  assert.deepEqual(workflow.concurrency, {
    group: 'governance-${{ inputs.crate }}-release',
    'cancel-in-progress': false,
  });
  const { source, prepare, 'check-tag': checkTag, publish, verify } = workflow.jobs;
  assert.deepEqual(Object.keys(workflow.jobs), [
    'source',
    'prepare',
    'check-tag',
    'publish',
    'verify',
  ]);
  for (const job of [source, prepare, checkTag, publish]) {
    assert.match(job.if, /github.actor_id == '5003361'/);
    assert.match(job.if, /github.ref == 'refs\/heads\/main' && github.ref_protected/);
    assert.match(job.if, /github.run_attempt == 1/);
  }
  assert.match(prepare.if, /&& !inputs\.publish$/);
  assert.match(checkTag.if, /^inputs\.publish &&/);
  assert.equal(prepare.needs, 'source');
  assert.equal(checkTag.needs, 'source');
  assert.match(publish.if, /^inputs\.publish &&/);
  assert.doesNotMatch(publish.if, /always\(|failure\(|cancelled\(/);
  assert.deepEqual(publish.needs, ['source', 'check-tag']);
  assert.equal(publish.environment, 'cargo-release');
  assert.deepEqual(publish.permissions, { contents: 'read', actions: 'read', 'id-token': 'write' });
  assert.deepEqual(verify.needs, ['source', 'check-tag', 'publish']);
  const commands: string[] = [];
  for (const job of [source, prepare, checkTag, publish, verify]) {
    if (job !== source) assert.equal(job.env.VERSION, '${{ needs.source.outputs.version }}');
    if (job !== publish) {
      assert.equal(job.permissions, undefined);
      assert.equal(job.environment, undefined);
    }
    for (const step of job.steps) {
      if (step.uses) assert.match(step.uses, /@[a-f0-9]{40}$/);
      if (step.run) {
        execFileSync('bash', ['-n'], { input: step.run });
        if (job === publish) commands.push(step.run);
        else assert.doesNotMatch(step.run, /cargo publish (?!.*--dry-run)/);
      }
    }
  }
  const gate = checkTag.steps.at(-1).run;
  assert.ok(gate.includes('.path == ".github/workflows/publish-crates.yml"'));
  assert.ok(gate.includes('tag="$PROJECT@$VERSION"'));
  assert.ok(gate.includes('--name "$ARTIFACT"'));
  assert.ok(gate.includes('grep -Fx "Release $CRATE $VERSION on crates.io" signed.txt'));
  assert.ok(gate.includes('grep -Fx "Previous $PREVIOUS $CHECKSUM" signed.txt'));
  assert.match(gate, /VALIDSIG 4CB58E81A63C37FC933C578B53A258C0E458B590 /);
  assert.match(gate, /\.object\.sha == \$sha/);
  assert.match(gate, /\.head_sha == \$sha and \.run_attempt == 1 and \.conclusion == "success"/);
  assert.match(gate, /cmp signed\.txt reviewed\/release\.txt/);
  assert.ok(gate.includes('grep -Fx "$digest  $file" signed.txt'));
  const download = publish.steps[1].with;
  assert.equal(download.name, '${{ env.ARTIFACT }}');
  assert.equal(download.name, prepare.steps.at(-1).with.name);
  assert.equal(download['run-id'], '${{ needs.check-tag.outputs.run }}');
  assert.equal(download['github-token'], '${{ github.token }}');
  assert.equal(publish.env.TAG_OID, '${{ needs.check-tag.outputs.oid }}');
  assert.match(commands[0], /test "\$oid" = "\$TAG_OID"/);
  assert.ok(commands[0].includes('$RECORD  release.txt'));
  assert.ok(commands[0].includes('$DIGEST  $CRATE-$VERSION.crate'));
  assert.match(commands[1], /publish --locked --dry-run --no-verify/);
  assert.match(commands[1], /cmp .*tmp-crate/);
  assert.match(commands[2], /\.run_attempt == \$attempt/);
  assert.match(publish.steps.at(-2).uses, /^rust-lang\/crates-io-auth-action@/);
  assert.equal(
    publish.steps.at(-1).run,
    'cargo publish --locked --no-verify --registry crates-io -p "$CRATE"',
  );
  assert.match(verify.steps.at(-1).run, /qualify-crate\.py --registry/);
  assert.match(prepare.steps.at(-2).run, /qualify-crate\.py --runtime/);
  assert.ok(
    verify.steps.at(-1).run.includes('qualify-crate.py --runtime "$dist/$file" --registry'),
  );
  assert.ok(verify.steps.at(-1).run.includes('check-dbt.py "$dist/$file" --registry'));
  assert.ok(verify.steps.at(-1).run.includes('.version.trustpub_data'));
});

test('only the protected first Bitol upload uses the creation token', () => {
  const { parse } = createRequire(require.resolve('nx/package.json'))('yaml');
  const workflow = parse(readFileSync('.github/workflows/publish-crates.yml', 'utf8'));
  const { source, prepare, publish, verify } = workflow.jobs;
  const [history, first, auth, update] = publish.steps.slice(-4);
  assert.deepEqual(history, source.steps.at(-1));
  assert.equal(history.if, "inputs.crate == 'bitol'");
  assert.equal(history.env.PUBLISH, '${{ inputs.publish }}');
  assert.match(source.steps[1].run, /if version != '0\.0\.1'/);
  assert.match(prepare.steps.at(-2).run, /qualify-crate\.py --bitol/);
  assert.equal(first.if, "inputs.crate == 'bitol' && needs.source.outputs.version == '0.0.1'");
  assert.equal(first.env.CARGO_REGISTRY_TOKEN, '${{ secrets.CARGO_REGISTRY_TOKEN }}');
  assert.equal(JSON.stringify(workflow).split('secrets.CARGO_REGISTRY_TOKEN').length, 2);
  assert.equal(auth.if, "inputs.crate != 'bitol'");
  assert.equal(update.if, auth.if);
  assert.equal(update.env.CARGO_REGISTRY_TOKEN, '${{ steps.auth.outputs.token }}');
  assert.ok(first.run.endsWith(update.run + '\n'));

  // Exercise the real upload guard with a stub. Missing credentials must stop Cargo.
  const upload = (token: string) =>
    execFileSync('bash', ['-ec', 'cargo() { echo "$*"; }\n' + first.run], {
      env: { CRATE: 'anarchitects-governance-bitol', CARGO_REGISTRY_TOKEN: token },
      encoding: 'utf8',
    });
  assert.throws(() => upload(''));
  assert.equal(
    upload('synthetic').trim(),
    'publish --locked --no-verify --registry crates-io -p anarchitects-governance-bitol',
  );
  const receipt = verify.steps.at(-1).run;
  assert.match(receipt, /\.published_by\.id == 453024/);
  assert.ok(receipt.includes('qualify-crate.py --bitol "$dist/$file" --registry'));
});

test('daily RVB monitoring only reads metadata and retains the plan', () => {
  const { parse } = createRequire(require.resolve('nx/package.json'))('yaml');
  const text = readFileSync('.github/workflows/rvb-watch.yml', 'utf8');
  const workflow = parse(text);
  assert.deepEqual(workflow.on.schedule, [{ cron: '17 5 * * *' }]);
  assert.deepEqual(workflow.permissions, { contents: 'read' });
  assert.deepEqual(Object.keys(workflow.jobs), ['watch', 'node']);
  const job = workflow.jobs.watch;
  assert.match(job.if, /github\.ref == 'refs\/heads\/main'/);
  assert.deepEqual(job.permissions, { contents: 'read', actions: 'read' });
  assert.equal(job.environment, undefined);
  assert.equal(job['runs-on'], 'ubuntu-24.04');
  assert.equal(job['timeout-minutes'], 2);
  assert.equal(job.steps.length, 4);
  const [checkout, plan, select, upload] = job.steps;
  assert.equal(select.run, 'python3 tools/parity/rvb/pilot.py select');
  assert.equal(select.if, undefined);
  assert.match(select.env.GH_TOKEN, /github\.event_name == 'schedule' && github\.run_attempt == 1/);
  assert.match(select.env.GH_TOKEN, /vars\.RVB_NODE_PILOT != '' && github\.token/);
  assert.match(checkout.uses, /^actions\/checkout@[a-f0-9]{40}$/);
  assert.equal(checkout.with['persist-credentials'], false);
  assert.equal(
    plan.run,
    'python3 tools/parity/rvb/rvb.py plan --event daily --watch --output reports/rvb/watch.json',
  );
  assert.match(upload.uses, /^actions\/upload-artifact@[a-f0-9]{40}$/);
  assert.equal(upload.if, 'always()');
  assert.equal(upload.with.path, 'reports/rvb/watch.json');
  assert.equal(upload.with['retention-days'], 7);
  assert.doesNotMatch(text, /secrets\.|workflow_call/);
  const pilot = workflow.jobs.node;
  assert.equal(pilot.needs, 'watch');
  assert.equal(pilot.permissions, undefined);
  assert.equal(pilot.environment, undefined);
  assert.equal(pilot['runs-on'], 'ubuntu-24.04');
  assert.equal(pilot['timeout-minutes'], 5);
  assert.match(pilot.if, /github\.event_name == 'schedule' && github\.run_attempt == 1/);
  assert.match(pilot.if, /needs\.watch\.outputs\.version != '' && vars\.RVB_NODE_PILOT != ''/);
  assert.equal(pilot.steps.length, 3);
  assert.deepEqual(pilot.steps[0], checkout);
  assert.equal(pilot.steps[1].run, 'python3 tools/parity/rvb/pilot.py run');
  assert.doesNotMatch(JSON.stringify(pilot), /github\.token|GH_TOKEN/);
  assert.equal(pilot.steps[2].uses, upload.uses);
  assert.equal(pilot.steps[2].with.path, 'reports/rvb/node.json');
  assert.equal(pilot.steps[2].with['retention-days'], 7);
});

test('general rolling proofs stay manual, read-only and separate from operational checks', () => {
  const { parse } = createRequire(require.resolve('nx/package.json'))('yaml');
  const workflow = parse(readFileSync('.github/workflows/rvb.yml', 'utf8'));
  assert.deepEqual(Object.keys(workflow.on), ['workflow_dispatch']);
  assert.deepEqual(workflow.permissions, { contents: 'read' });
  assert.deepEqual(Object.keys(workflow.jobs), ['verify']);
  const job = workflow.jobs.verify;
  assert.equal(job.permissions, undefined);
  assert.equal(job.environment, undefined);
  assert.equal(job.env.NX_NO_CLOUD, 'true');
  assert.equal(job.env.NX_SKIP_NX_CACHE, 'true');
  assert.equal(job['runs-on'], 'ubuntu-24.04');
  const options = workflow.on.workflow_dispatch.inputs.proof.options;
  const commands = job.steps.map((step: { run?: string }) => step.run).join('\n');
  for (const proof of options) assert.ok(commands.includes(proof + ')'));
  for (const step of job.steps) {
    if (step.uses) assert.match(step.uses, /@[a-f0-9]{40}$/);
  }
  assert.doesNotMatch(commands, /\b(?:publish|git push|gh api)\b/);
});

test('Core and agov compatibility covers each supported host and Node LTS engine', () => {
  const { parse } = createRequire(require.resolve('nx/package.json'))('yaml');
  const workflow = parse(readFileSync('.github/workflows/compatibility.yml', 'utf8'));
  assert.deepEqual(workflow.permissions, { contents: 'read' });
  assert.equal(workflow.env.NX_NO_CLOUD, 'true');
  const job = workflow.jobs.compatibility;
  assert.equal(job.env.NX_DISABLE_REMOTE_CACHE, 'true');
  assert.equal(job.env.NX_DAEMON, 'false');
  const native = job.steps.find((step: { id?: string }) => step.id === 'native');
  assert.match(native.run, /yarn install --immutable/);
  assert.match(native.run, /yarn nx run governance-core-napi:node-prepare/);
  for (const host of [
    'x86_64-unknown-linux-gnu',
    'x86_64-pc-windows-msvc',
    'aarch64-apple-darwin',
  ]) {
    assert.ok(
      job.strategy.matrix.include.some((row: { host: string }) => row.host === host),
      host,
    );
  }
  const rows: { os: string; arch: string; runner: string }[] = job.strategy.matrix.include;
  assert.equal(job.strategy['fail-fast'], false);
  assert.equal(rows.length, 6);
  assert.equal(new Set(rows.map((row) => row.runner)).size, 6);
  for (const os of ['linux', 'darwin', 'win32']) {
    assert.deepEqual(
      rows
        .filter((row) => row.os === os)
        .map((row) => row.arch)
        .sort(),
      ['arm64', 'x64'],
    );
  }
  for (const major of [22, 24, 26]) {
    const setup = job.steps.find((step: { id?: string }) => step.id === 'node' + major);
    assert.equal(setup.with['node-version'], major + '.x');
    assert.equal(setup.with.architecture, '${{ matrix.arch }}');
    assert.ok(
      job.steps.some(
        (step: { run?: string }) =>
          step.run ===
          'node tools/parity/compatibility.mjs ${{ matrix.os }} ${{ matrix.arch }} ' + major,
      ),
    );
  }
});
