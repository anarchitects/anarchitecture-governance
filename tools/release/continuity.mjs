// Private bridge between Community's immutable evidence and Nx in the new repository.
// All writable refs, synthetic commits and release files live in disposable clones.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import {
  appendFileSync,
  cpSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { checkSource, comparison, sha256 as sha } from './source.mjs';

const core = 'governance-core';
const rust = core + '-rust';
const root = 'packages/governance/core';
const read = (file) => readFileSync(file, 'utf8');
const baseline = JSON.parse(read('docs/community-baseline.json'));
const commits = new Map(
  read('docs/community-history.tsv')
    .trim()
    .split('\n')
    .slice(1)
    .map((row) => row.split('\t')),
);
// The first npm tag changed only Community's CI. Its selected file tree is identical.
commits.set(
  '7696412cd2eaadb2a4c544bb2d990bf531ee136e',
  commits.get('772a07cad31533affeacd9c4d74bf13e3ddb1c55'),
);
const anchor = comparison.commit;
// The no-op belongs to the accepted cutover. Later feature commits must count.
const cutover = '9efdbf4a27a2eb814180803bdd9b1dacafd95000';
const cargoInput = '8f4759123ba723141813874d72d019860236a43a';
const expected = { [core]: baseline.npm.manifestVersion, [rust]: baseline.cargo.manifestVersion };
const notesHash = 'e0e28163b77b1a777a23f95bb7c3e0dd0e25356044a43e5044e5e417c20b8e60';

function isolated(source, task) {
  const scratch = realpathSync(mkdtempSync(join(tmpdir(), 'core-history-')));
  const work = join(scratch, 'checkout');
  const env = {
    HOME: scratch,
    TMPDIR: scratch,
    PATH: process.env.PATH,
    GIT_CONFIG_GLOBAL: '/dev/null',
    GIT_CONFIG_NOSYSTEM: '1',
    CARGO_HOME: process.env.CARGO_HOME ?? join(process.env.HOME, '.cargo'),
    RUSTUP_HOME: process.env.RUSTUP_HOME ?? join(process.env.HOME, '.rustup'),
    CARGO_NET_OFFLINE: 'true',
    YARN_ENABLE_NETWORK: 'false',
    npm_config_offline: 'true',
    NX_DAEMON: 'false',
    NX_ISOLATE_PLUGINS: 'false',
    NX_NO_CLOUD: 'true',
    NX_ANALYTICS: 'false',
    CORE_REHEARSAL: work,
    NX_WORKSPACE_ROOT_PATH: work,
  };
  const run = (command, ...args) =>
    execFileSync(command, args, {
      cwd: work,
      env,
      encoding: 'utf8',
      stdio: ['ignore', 'pipe', 'pipe'],
    }).trim();
  const git = (...args) => run('git', ...args);
  function preview(project) {
    const output = join(scratch, project + '.json');
    const log = run(process.execPath, 'tools/release/version.mjs', project, output);
    let result;
    try {
      result = JSON.parse(read(output));
    } catch (error) {
      console.error(log);
      throw error;
    }
    console.log(project, result.currentVersion, '→', result.newVersion ?? 'unchanged');
    return result;
  }
  try {
    execFileSync(
      'git',
      ['clone', '-q', '--no-checkout', '--no-hardlinks', '--', realpathSync(source), work],
      { env },
    );
    git('remote', 'remove', 'origin');
    env.GIT_ALLOW_PROTOCOL = '';
    assert.equal(git('rev-parse', '--is-shallow-repository'), 'false');
    task({ work, git, preview });
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
}

function installTools(work) {
  symlinkSync(resolve('node_modules'), join(work, 'node_modules'), 'dir');
  cpSync('tools/release', join(work, 'tools/release'), { recursive: true });
}

function verifySources({ git, work, preview }) {
  assert.equal(git('rev-parse', 'HEAD'), baseline.source.commit, 'Refresh #4 before replay');
  const tags = git('tag', '--list', core + '@*', rust + '@*').split('\n');
  assert.deepEqual(tags.sort(), Object.keys(baseline.tags).sort());
  for (const [tag, ref] of Object.entries(baseline.tags)) {
    assert.equal(git('rev-parse', 'refs/tags/' + tag), ref.object);
    assert.equal(git('rev-parse', tag + '^{commit}'), ref.commit);
    git('merge-base', '--is-ancestor', ref.commit, 'HEAD');
    const filtered = commits.get(ref.commit);
    assert.ok(filtered, tag);
    const tree = execFileSync('git', ['rev-parse', filtered + ':' + root], {
      encoding: 'utf8',
    }).trim();
    assert.equal(tree, git('rev-parse', ref.commit + ':' + root), tag);
  }
  // Match the immutably pinned preparation record and both uploaded files.
  git('switch', '--detach', '--quiet', baseline.source.commit);
  const retained = join(work, '.release/governance-809');
  const bytes = readFileSync(join(work, baseline.evidence.receipt));
  assert.equal(sha(bytes), baseline.evidence.receiptSha256);
  const receipt = JSON.parse(bytes);
  assert.equal(receipt.source, baseline.evidence.producerCommit);
  assert.equal(receipt.tree, baseline.evidence.producerTree);
  assert.equal(sha(readFileSync(join(retained, 'versions.json'))), receipt.versionPreviewSha256);
  assert.equal(
    sha(readFileSync(join(retained, 'inputs/published-0.4.4.tgz'))),
    baseline.npm.archives['0.4.4'].sha256,
  );
  assert.deepEqual(
    receipt.artifacts.map((a) => a.sha256).sort(),
    [baseline.cargo.sha256, baseline.npm.archives['0.4.5'].sha256].sort(),
  );
  for (const artifact of receipt.artifacts) {
    assert.equal(sha(readFileSync(join(retained, artifact.filename))), artifact.sha256);
  }
  // Git's path filter dropped workspace changes that influenced Nx affected selection.
  // Derive the historical bump from the original history, using only Core as release scope.
  const producer = baseline.evidence.producerCommit;
  assert.equal(git('rev-parse', producer + '^{tree}'), baseline.evidence.producerTree);
  git('switch', '--detach', '--quiet', producer);
  installTools(work);
  writeFileSync(
    join(work, 'package.json'),
    JSON.stringify({ ...JSON.parse(read('package.json')), workspaces: [root] }),
  );
  writeFileSync(
    join(work, '.nxignore'),
    'apps\ntools\npackages/editorjs\npackages/nest\npackages/governance/host-dbt\npackages/governance/dbt-package\n',
  );
  writeFileSync(
    join(work, 'nx.json'),
    JSON.stringify({ plugins: [], release: JSON.parse(read('nx.json')).release }),
  );
  const previous = preview(core);
  assert.equal(previous.currentVersion, '0.4.4');
  assert.equal(previous.newVersion, '0.4.5');
  assert.equal(sha(previous.changelog), notesHash);
  console.log('Original tag objects, mapped Core trees and 0.4.5 changelog verified');
}

function checkDestination({ work, git, preview }, scenario, projects = [core, rust]) {
  const { commit: head } = checkSource(git);
  const tip = commits.get(baseline.tags[core + '@' + expected[core]].commit);
  git('merge-base', '--is-ancestor', tip, anchor);
  assert.equal(git('rev-parse', tip + ':' + root), baseline.source.paths[root]);
  // Replay the prepared crate from its pre-bump history. The pending version
  // has no release tag and cannot serve as its own comparison point.
  const manifest = root + '/rust/Cargo.toml';
  const prepared =
    !scenario &&
    projects.includes(rust) &&
    !git('show', head + ':' + manifest).includes('\nversion = "' + expected[rust] + '"\n');
  if (prepared) {
    git('diff', '--exit-code', cargoInput, head, '--', root + '/rust/src', 'Cargo.toml');
  }
  const revision = scenario?.revision ?? (scenario ? anchor : prepared ? cargoInput : head);
  console.log('Governance', revision, scenario?.message ?? 'current history');
  git('merge-base', '--is-ancestor', revision, head);
  git('switch', '--detach', '--quiet', revision);
  installTools(work);
  for (const [project, version] of Object.entries(expected)) {
    const tag = project + '@' + version;
    assert.equal(commits.get(baseline.tags[tag].commit), tip);
    // Compare from the first merged tree, excluding pre-import workspace setup.
    // These local markers are never pushed or presented as original signed tags.
    git('tag', tag, anchor);
  }
  if (scenario?.project) {
    const path = root + (scenario.project === core ? '/src/index.ts' : '/rust/src/lib.rs');
    appendFileSync(join(work, path), '\n// Disposable version probe\n');
    git(
      '-c',
      'user.name=Rehearsal',
      '-c',
      'user.email=test@example.invalid',
      'commit',
      '-q',
      '-m',
      scenario.message,
      '--',
      path,
    );
  }
  for (const project of projects) {
    const result = preview(project);
    assert.equal(result.currentVersion, expected[project]);
    if (prepared) {
      assert.ok(result.newVersion);
      // Allow TOML formatting changes here. Archive intake separately checks
      // Cargo.toml.orig byte for byte against the committed manifest.
      const parse = (input) =>
        JSON.parse(
          execFileSync(
            'python3',
            [
              '-I',
              '-c',
              'import json, sys, tomllib; print(json.dumps(tomllib.loads(sys.stdin.read())))',
            ],
            { input, encoding: 'utf8' },
          ),
        );
      const reviewed = parse(read(join(work, manifest)));
      assert.equal(reviewed.package.publish, false);
      reviewed.package.publish = ['crates-io'];
      reviewed.package.include.splice(2, 0, 'CHANGELOG.md');
      assert.deepEqual(parse(git('show', head + ':' + manifest)), reviewed);
      for (const path of [
        'Cargo.lock',
        root + '/rust/CHANGELOG.md',
        ...['cli', 'dbt', 'runtime'].map((name) => 'packages/governance/' + name + '/Cargo.toml'),
      ]) {
        assert.equal(read(join(work, path)).trim(), git('show', head + ':' + path), path);
      }
    }
    if (scenario) {
      assert.equal(result.newVersion, scenario[project] ?? null);
      if (scenario.project === project && result.newVersion)
        assert.ok(result.changelog.includes('version probe'), result.changelog);
    } else {
      console.log(result.changelog);
      if (process.argv[2] !== 'preview')
        assert.equal(result.newVersion, null, 'Extraction should not release');
    }
    if (result.newVersion) assert.ok(!baseline.tags[project + '@' + result.newVersion]);
  }
}

switch (process.argv[2]) {
  case 'source':
    isolated(process.env.COMMUNITY_REPO || '../anarchitecture-community', verifySources);
    break;
  case 'test':
    isolated('.', (copy) =>
      checkDestination(copy, { revision: cutover, message: 'cutover no-op' }),
    );
    for (const scenario of [
      { project: rust, message: 'build: version probe' },
      { project: core, message: 'feat(governance-core): version probe', [core]: '0.4.6' },
      {
        project: rust,
        message: 'fix(governance-core-rust): version probe',
        [rust]: '0.0.2',
        [core]: '0.4.6',
      },
      { project: core, message: 'feat(governance-core)!: version probe', [core]: '0.5.0' },
    ])
      isolated('.', (copy) => checkDestination(copy, scenario));
    break;
  case 'unchanged':
  case 'preview':
    for (const project of [core, rust])
      isolated('.', (copy) => checkDestination(copy, undefined, [project]));
    break;
  default:
    throw new Error('Expected source, test, unchanged or preview');
}
