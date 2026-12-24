import assert from 'node:assert/strict';
import { test } from 'node:test';
import { verifyApprovals } from './approvals.mjs';
import { inspectControls, verifyEnvironment, verifyMain } from './controls.mjs';
import { repository } from './source.mjs';

const rule = {
  pattern: 'main',
  requiresApprovingReviews: true,
  dismissesStaleReviews: true,
  requiresCommitSignatures: true,
  requiresConversationResolution: true,
  isAdminEnforced: true,
  requiresStatusChecks: true,
  requiresStrictStatusChecks: true,
  restrictsPushes: true,
  requiredStatusChecks: [{ context: 'main', app: { databaseId: 15368 } }],
  allowsForcePushes: false,
  allowsDeletions: false,
  bypassPullRequestAllowances: { totalCount: 0 },
  bypassForcePushAllowances: { totalCount: 0 },
  pushAllowances: {
    totalCount: 1,
    nodes: [{ actor: { __typename: 'User', login: 'vrxj81', databaseId: 5003361 } }],
  },
};
const repo = {
  nameWithOwner: repository,
  databaseId: 1504214098,
  visibility: 'PRIVATE',
  autoMergeAllowed: false,
  defaultBranchRef: { name: 'main', target: { oid: 'head' }, branchProtectionRule: rule },
};

test('private handoff requires the current main rule and its named human updater', () => {
  assert.equal(verifyMain(repo, 'head').updater, 'vrxj81');
  assert.throws(() => verifyMain(repo, 'old'));
  for (const change of [{ databaseId: 1 }, { visibility: 'PUBLIC' }, { autoMergeAllowed: true }])
    assert.throws(() => verifyMain({ ...repo, ...change }, 'head'));
  for (const key of Object.keys(rule)) {
    const copy = structuredClone(repo);
    const policy = copy.defaultBranchRef.branchProtectionRule;
    if (typeof policy[key] === 'boolean') policy[key] = !policy[key];
    else delete policy[key];
    assert.throws(() => verifyMain(copy, 'head'), key);
  }
  for (const change of [
    (r) => r.bypassPullRequestAllowances.totalCount++,
    (r) => r.bypassForcePushAllowances.totalCount++,
    (r) => r.pushAllowances.totalCount++,
    (r) => r.pushAllowances.nodes[0].actor.databaseId++,
    (r) => r.requiredStatusChecks[0].app.databaseId++,
    (r) => delete r.requiredStatusChecks[0].app,
    (r) => r.requiredStatusChecks.push(r.requiredStatusChecks[0]),
  ]) {
    const copy = structuredClone(repo);
    change(copy.defaultBranchRef.branchProtectionRule);
    assert.throws(() => verifyMain(copy, 'head'));
  }
});

test('public readback requires the visibility change and retains all handoff checks', () => {
  const visible = { ...repo, visibility: 'PUBLIC' };
  assert.throws(() => verifyMain(repo, 'head', 'PUBLIC'));
  assert.throws(() => verifyMain(visible, 'head'));
  assert.throws(() => verifyMain({ ...repo, visibility: 'INTERNAL' }, 'head', 'INTERNAL'));
  assert.throws(() => verifyMain(visible, 'old', 'PUBLIC'));
  assert.throws(() => verifyMain({ ...visible, autoMergeAllowed: true }, 'head', 'PUBLIC'));
  const report = inspectControls(
    { commit: 'head' },
    (path) => {
      if (path === 'environments?per_page=100') return { total_count: 0, environments: [] };
      throw new Error('inaccessible');
    },
    () => visible,
    'PUBLIC',
  );
  assert.equal(report.expectedVisibility, 'PUBLIC');
  assert.equal(report.verified.main.visibility, 'PUBLIC');
  assert.deepEqual(Object.keys(report.failures).sort(), [
    'cargo-release',
    'ci',
    'npm-release',
    'tags',
  ]);
});

function environment(name) {
  return {
    id: 101,
    name,
    can_admins_bypass: false,
    deployment_branch_policy: { custom_branch_policies: true, protected_branches: false },
    protection_rules: [
      {
        type: 'required_reviewers',
        prevent_self_review: false,
        reviewers: [{ type: 'User', reviewer: { login: 'vrxj81', id: 5003361 } }],
      },
      { type: 'branch_policy' },
    ],
  };
}
const policies = { total_count: 1, branch_policies: [{ name: 'main', type: 'branch' }] };

test('each publisher needs a visible reviewer and exactly the main branch, including selector type', () => {
  for (const name of ['npm-release', 'cargo-release']) {
    const check = (env, policy = policies) =>
      verifyEnvironment(
        name,
        {
          total_count: 1,
          environments: [env],
        },
        (path) => {
          assert.equal(path, 'environments/' + name + '/deployment-branch-policies');
          return policy;
        },
      );
    assert.equal(check(environment(name)).branch, 'main');
    for (const change of [
      (env) => delete env.id,
      (env) => delete env.can_admins_bypass,
      (env) => {
        env.can_admins_bypass = true;
      },
      (env) => {
        env.deployment_branch_policy.protected_branches = true;
      },
      (env) => env.protection_rules.pop(),
      (env) => env.protection_rules.shift(),
      (env) => {
        env.protection_rules[0].prevent_self_review = true;
      },
      (env) => env.protection_rules[0].reviewers[0].reviewer.id++,
      (env) => env.protection_rules[0].reviewers.push({ type: 'Team' }),
    ]) {
      const env = environment(name);
      change(env);
      assert.throws(() => check(env));
    }
    for (const policy of [
      { ...policies, total_count: 2 },
      { total_count: 1, branch_policies: [{ name: 'main', type: 'tag' }] },
      { total_count: 1, branch_policies: [{ name: '*', type: 'branch' }] },
    ])
      assert.throws(() => check(environment(name), policy));
  }
});

test('readback keeps independent evidence when another control is absent or unreadable', () => {
  const inspect = (listing) =>
    inspectControls(
      { commit: 'head' },
      (path) => {
        if (path === 'environments?per_page=100') return listing;
        if (path === 'environments/npm-release/deployment-branch-policies') return policies;
        throw new Error('inaccessible');
      },
      () => repo,
    );
  const partial = inspect({ total_count: 1, environments: [environment('npm-release')] });
  assert.equal(partial.verified.main.commit, 'head');
  assert.equal(partial.verified['npm-release'].reviewer, 'vrxj81');
  assert.deepEqual(Object.keys(partial.failures).sort(), ['cargo-release', 'ci', 'tags']);
  for (const listing of [
    { total_count: 0, environments: [] },
    { total_count: 2, environments: [environment('npm-release')] },
  ]) {
    const { failures } = inspect(listing);
    for (const name of ['npm-release', 'cargo-release']) assert.ok(failures[name]);
  }
});

test('rehearsal binds both reviews to the owner, current environments and successful main dispatch', () => {
  const user = { login: 'vrxj81', id: 5003361 };
  const passed = { status: 'completed', conclusion: 'success' };
  const run = {
    ...passed,
    id: 43,
    run_attempt: 1,
    path: '.github/workflows/release-review.yml',
    event: 'workflow_dispatch',
    head_branch: 'main',
    head_sha: 'head',
    repository: { full_name: repository },
    head_repository: { full_name: repository },
    actor: { ...user },
    triggering_actor: { ...user },
  };
  const jobs = [
    ['source', 'Check protected main and the integrated CI attempt'],
    ['npm-review', 'Confirm npm review'],
    ['cargo-review', 'Confirm cargo review'],
  ].map(([name, step], i) => ({
    ...passed,
    name,
    id: 100 + i,
    run_id: 43,
    run_attempt: 1,
    head_sha: 'head',
    steps: [{ ...passed, name: step }],
  }));
  const environments = [
    { name: 'npm-release', id: 1 },
    { name: 'cargo-release', id: 2 },
  ];
  const fixture = {
    run,
    current: structuredClone(run),
    jobs,
    head: 'head',
    controls: {
      source: { commit: 'head' },
      failures: {},
      verified: {
        main: { visibility: 'PUBLIC', commit: 'head' },
        'npm-release': { id: 1 },
        'cargo-release': { id: 2 },
      },
    },
    reviews: [{ state: 'approved', user, environments }],
  };
  function inspect(input, id = '43') {
    let reads = 0;
    return verifyApprovals(id, input.controls, (path) => {
      if (path === 'actions/runs/43') return reads++ ? input.current : input.run;
      if (path === 'actions/runs/43/attempts/1/jobs')
        return { total_count: input.jobs.length, jobs: input.jobs };
      if (path === 'actions/runs/43/approvals') return input.reviews;
      if (path === 'branches/main') return { commit: { sha: input.head } };
      assert.fail(path);
    });
  }
  const result = inspect(fixture);
  assert.deepEqual(result.approvals, ['cargo-release', 'npm-release']);
  assert.deepEqual(result.mutations, []);
  const separate = environments.map((env) => ({ state: 'approved', user, environments: [env] }));
  assert.deepEqual(inspect({ ...fixture, reviews: separate }), result);
  for (const id of ['', '0', '43/approvals', '9007199254740993'])
    assert.throws(() => inspect(fixture, id));
  for (const change of [
    (f) => (f.controls.failures.tags = 'blocked'),
    (f) => (f.controls.verified.main.visibility = 'PRIVATE'),
    (f) => (f.run.head_repository.full_name = 'fork'),
    (f) => (f.run.path = '.github/workflows/ci.yml'),
    (f) => (f.run.event = 'push'),
    (f) => f.run.actor.id++,
    (f) => (f.run.triggering_actor.login = 'other'),
    (f) => (f.run.head_sha = 'old'),
    (f) => f.run.run_attempt++,
    (f) => f.current.run_attempt++,
    (f) => (f.head = 'moved'),
    (f) => f.jobs.pop(),
    (f) => (f.jobs[0].conclusion = 'skipped'),
    (f) => (f.jobs[1].conclusion = 'skipped'),
    (f) => (f.jobs[2].steps[0].conclusion = 'failure'),
    (f) => (f.jobs[1].head_sha = 'other'),
    (f) => f.reviews.pop(),
    (f) => (f.reviews[0].state = 'rejected'),
    (f) => f.reviews[0].user.id++,
    (f) => f.reviews[0].environments.pop(),
    (f) => f.reviews[0].environments[0].id++,
    (f) => f.reviews[0].environments.push({ name: 'npm-release', id: 1 }),
  ]) {
    const copy = structuredClone(fixture);
    change(copy);
    assert.throws(() => inspect(copy), String(change));
  }
});
