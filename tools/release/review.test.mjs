import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { inspectCI, requireProtected } from './ci.mjs';
import { verifyTagProtection } from './tag-protection.mjs';
import { namespace, verifyReview } from './review.mjs';
import { checkSource, comparison, repository } from './source.mjs';

test('release source review is manual, read-only and restricted to protected main', () => {
  const { parse } = createRequire(import.meta.resolve('nx/package.json'))('yaml');
  const workflow = parse(readFileSync('.github/workflows/release-review.yml', 'utf8'));
  const { rehearse_approvals: option } = workflow.on.workflow_dispatch.inputs;
  assert.deepEqual(Object.keys(workflow.on), ['workflow_dispatch']);
  assert.equal(option.type, 'boolean');
  assert.equal(option.default, false);
  assert.deepEqual(workflow.permissions, { actions: 'read', contents: 'read' });
  assert.deepEqual(workflow.concurrency, {
    group: 'governance-core-release',
    'cancel-in-progress': false,
  });
  assert.deepEqual(Object.keys(workflow.jobs).sort(), ['cargo-review', 'npm-review', 'source']);
  for (const line of ['npm', 'cargo']) {
    assert.deepEqual(workflow.jobs[line + '-review'], {
      needs: 'source',
      if: "inputs.rehearse_approvals && github.actor_id == '5003361' && github.run_attempt == '1'",
      'runs-on': 'ubuntu-latest',
      'timeout-minutes': 2,
      permissions: {},
      environment: { name: line + '-release', deployment: false },
      steps: [
        { name: 'Confirm ' + line + ' review', run: 'echo "Rehearsal only for $GITHUB_SHA"' },
      ],
    });
  }
  const { source } = workflow.jobs;
  assert.equal(
    source.if,
    "github.repository == '" +
      repository +
      "' && github.ref == 'refs/heads/main' && github.ref_protected",
  );
  assert.equal(source.permissions, undefined);
  assert.equal(source.environment, undefined);
  assert.equal(source.steps.length, 3);
  assert.match(source.steps[0].uses, /^actions\/checkout@[a-f0-9]{40}$/);
  assert.equal(source.steps[0].with['persist-credentials'], false);
  assert.equal(source.steps[0].with['fetch-depth'], 0);
  assert.match(source.steps[1].uses, /^actions\/setup-node@[a-f0-9]{40}$/);
  assert.equal(
    source.steps[2].run.trim(),
    'test "$(git rev-parse HEAD)" = "$GITHUB_SHA"\nnode tools/release/ci.mjs',
  );
});

test('first comparison rejects shallow checkouts, changed trees and destination release tags', () => {
  const run =
    (changes = {}) =>
    (...args) => {
      const command = args.join(' ');
      const values = {
        'rev-parse HEAD': 'head',
        'rev-parse --is-shallow-repository': 'false',
        ['rev-parse ' + comparison.commit + '^{tree}']: comparison.tree,
        ['merge-base --is-ancestor ' + comparison.commit + ' head']: '',
        'tag --list governance-core@* governance-core-rust@*': '',
        'rev-parse head^{tree}': 'tree',
        ...changes,
      };
      assert.ok(Object.hasOwn(values, command));
      return values[command];
    };
  assert.equal(checkSource(run()).tree, 'tree');
  for (const change of [
    { 'rev-parse --is-shallow-repository': 'true' },
    { ['rev-parse ' + comparison.commit + '^{tree}']: 'other' },
    { 'tag --list governance-core@* governance-core-rust@*': 'governance-core@0.4.5' },
  ])
    assert.throws(() => checkSource(run(change)));
});

test('CI attribution rejects forks, stale or skipped jobs, reruns and moved main', () => {
  const source = { commit: 'head', tree: 'tree' };
  const passed = { status: 'completed', conclusion: 'success' };
  const run = {
    ...passed,
    id: 21,
    run_attempt: 1,
    path: '.github/workflows/ci.yml',
    event: 'push',
    head_sha: source.commit,
    head_branch: 'main',
    repository: { full_name: repository },
    head_repository: { full_name: repository },
  };
  const job = {
    ...passed,
    id: 42,
    run_id: 21,
    run_attempt: 1,
    name: 'main',
    head_sha: source.commit,
    steps: [
      'Run yarn nx run workspace-checks:test',
      'Verify the affected projects or the full workspace',
    ].map((name) => ({ ...passed, name })),
  };
  const branch = {
    protected: true,
    commit: { sha: source.commit, commit: { tree: { sha: source.tree } } },
  };
  const fixture = { run, job, branch, latest: { ...run } };
  function inspect({ run, job, branch, latest }) {
    return inspectCI(
      source,
      (route) =>
        ({
          'actions/workflows/ci.yml/runs?event=push&branch=main&head_sha=head': {
            total_count: 1,
            workflow_runs: [run],
          },
          'actions/runs/21/attempts/1/jobs': { total_count: 1, jobs: [job] },
          'actions/runs/21': latest,
          'branches/main': branch,
        })[route],
    );
  }
  assert.equal(inspect(fixture).job, 42);
  requireProtected(inspect(fixture));
  const unprotected = structuredClone(fixture);
  unprotected.branch.protected = false;
  assert.throws(() => requireProtected(inspect(unprotected)), /unprotected/);
  for (const change of [
    (f) => (f.run.head_repository.full_name = 'fork'),
    (f) => (f.run.event = 'pull_request'),
    (f) => (f.run.path = 'other.yml'),
    (f) => (f.run.head_sha = 'other'),
    (f) => (f.run.conclusion = 'failure'),
    (f) => f.job.run_attempt++,
    (f) => f.job.steps.pop(),
    (f) => (f.job.steps[0].conclusion = 'skipped'),
    (f) => f.latest.run_attempt++,
    (f) => (f.branch.commit.sha = 'moved'),
    (f) => (f.branch.commit.commit.tree.sha = 'other'),
  ]) {
    const copy = structuredClone(fixture);
    change(copy);
    assert.throws(() => inspect(copy));
  }
});

test('detached rehearsal signature binds exact bytes, identity, public key and namespace', (t) => {
  const scratch = mkdtempSync(join(tmpdir(), 'review-test-'));
  t.after(() => rmSync(scratch, { recursive: true, force: true }));
  const key = join(scratch, 'fixture');
  const signers = join(scratch, 'allowed');
  const signature = join(scratch, 'signature');
  const generate = (path) =>
    execFileSync('ssh-keygen', ['-q', '-t', 'ed25519', '-N', '', '-f', path]);
  generate(key);
  generate(key + '2');
  const trust = (identity, path) =>
    writeFileSync(signers, identity + ' ' + readFileSync(path + '.pub'));
  const bytes = Buffer.from('{"publishable":false}\n');
  const sign = (scope) =>
    writeFileSync(
      signature,
      execFileSync('ssh-keygen', ['-Y', 'sign', '-q', '-f', key, '-n', scope], { input: bytes }),
    );
  trust('vrxj81', key);
  sign(namespace);
  verifyReview(bytes, signers, signature);
  assert.throws(() => verifyReview(Buffer.from('{"publishable":true}\n'), signers, signature));
  trust('other', key);
  assert.throws(() => verifyReview(bytes, signers, signature));
  trust('vrxj81', key + '2');
  assert.throws(() => verifyReview(bytes, signers, signature));
  trust('vrxj81', key);
  sign('another-operation');
  assert.throws(() => verifyReview(bytes, signers, signature));
});

test('Core tag freeze and immutable history require active rules, exact scope and visible zero bypasses', () => {
  const rule = (id, name, types) => ({
    id,
    name,
    source: repository,
    source_type: 'Repository',
    target: 'tag',
    enforcement: 'active',
    bypass_actors: [],
    conditions: {
      ref_name: {
        include: ['refs/tags/governance-core@*', 'refs/tags/governance-core-rust@*'],
        exclude: [],
      },
    },
    rules: types.map((type) => ({ type })),
  });
  const fixture = [
    rule(1, 'governance-core-tag-history', ['update', 'deletion']),
    rule(2, 'governance-core-tag-creation-freeze', ['creation']),
  ];
  function check(rules, tag) {
    return verifyTagProtection(
      (route) =>
        ({
          'rulesets?includes_parents=false&per_page=100': rules,
          'rulesets/1': rules[0],
          'rulesets/2': rules[1],
          'git/matching-refs/tags/governance-core@': [],
          'git/matching-refs/tags/governance-core-rust@': [],
          ...tag,
        })[route],
    );
  }
  assert.equal(check(fixture).verified.length, 2);
  assert.throws(() => check(fixture.slice(0, 1)));
  assert.throws(() => check([...fixture, fixture[0]]));
  for (const change of [
    (r) => {
      r.enforcement = 'evaluate';
    },
    (r) => {
      r.source = 'anarchitects/anarchitecture-community';
    },
    (r) => {
      r.target = 'branch';
    },
    (r) => {
      delete r.bypass_actors;
    },
    (r) => r.bypass_actors.push({ actor_type: 'RepositoryRole' }),
    (r) => r.conditions.ref_name.include.pop(),
    (r) => r.conditions.ref_name.include.push('~ALL'),
    (r) => r.conditions.ref_name.exclude.push('refs/tags/governance-core@0.4.5'),
    (r) => r.rules.pop(),
  ]) {
    for (const index of [0, 1]) {
      const copy = structuredClone(fixture);
      change(copy[index]);
      assert.throws(() => check(copy));
    }
  }
  for (const prefix of ['governance-core@', 'governance-core-rust@']) {
    assert.throws(() =>
      check(fixture, { ['git/matching-refs/tags/' + prefix]: [{ ref: prefix + '0.0.1' }] }),
    );
  }
});
