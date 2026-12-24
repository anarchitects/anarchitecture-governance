// Read completed rehearsal evidence. This tool cannot dispatch or approve a job.
import assert from 'node:assert/strict';
import { github } from './ci.mjs';
import { inspectControls, owner } from './controls.mjs';
import { checkSource, repository } from './source.mjs';

function runNumber(value) {
  assert.match(value ?? '', /^[1-9]\d*$/, 'Set CORE_REVIEW_RUN_ID to the numeric dispatch run ID');
  const id = Number(value);
  assert.ok(Number.isSafeInteger(id));
  return id;
}

function succeeded(item) {
  assert.equal(item.status, 'completed', 'Incomplete rehearsal');
  assert.equal(item.conclusion, 'success', 'Failed or skipped rehearsal');
}

function verifyOwner(user) {
  assert.equal(user.login, owner.login, 'Unexpected actor');
  assert.equal(user.id, owner.databaseId, 'Unexpected account ID');
}

export function verifyApprovals(runId, controls, read = github) {
  const id = runNumber(runId);
  const { source, verified, failures } = controls;
  assert.deepEqual(failures, {}, 'Public controls must pass');
  assert.equal(verified.main.visibility, 'PUBLIC');
  assert.equal(verified.main.commit, source.commit);
  const route = 'actions/runs/' + id;
  function checkRun() {
    const run = read(route);
    assert.equal(run.id, id);
    assert.equal(run.repository.full_name, repository);
    assert.equal(run.head_repository.full_name, repository);
    assert.equal(
      run.path,
      '.github/workflows/release-review.yml',
      'Expected the release review workflow',
    );
    assert.equal(run.event, 'workflow_dispatch');
    assert.equal(run.head_branch, 'main');
    assert.equal(run.head_sha, source.commit, 'Rehearsal is for a different revision');
    // Review history belongs to the run, not to an individual attempt.
    assert.equal(run.run_attempt, 1, 'Use a fresh dispatch instead of a rerun');
    verifyOwner(run.actor);
    verifyOwner(run.triggering_actor);
    succeeded(run);
  }
  checkRun();
  const { total_count, jobs } = read(route + '/attempts/1/jobs');
  assert.equal(total_count, 3);
  assert.equal(jobs.length, 3);
  const evidence = {};
  for (const [name, step] of [
    ['source', 'Check protected main and the integrated CI attempt'],
    ['npm-review', 'Confirm npm review'],
    ['cargo-review', 'Confirm cargo review'],
  ]) {
    const job = jobs.find((entry) => entry.name === name);
    assert.ok(job && Number.isSafeInteger(job.id) && job.id > 0, 'Missing job ' + name);
    assert.equal(job.run_id, id);
    assert.equal(job.run_attempt, 1);
    assert.equal(job.head_sha, source.commit);
    succeeded(job);
    const matches = job.steps.filter((entry) => entry.name === step);
    assert.equal(matches.length, 1, step);
    succeeded(matches[0]);
    evidence[name] = job.id;
  }
  assert.equal(new Set(Object.values(evidence)).size, 3);
  const approvals = [];
  for (const review of read(route + '/approvals')) {
    assert.equal(review.state, 'approved', 'Unexpected review decision');
    verifyOwner(review.user);
    assert.ok(review.environments.length);
    for (const { name, id } of review.environments) {
      assert.ok(['npm-release', 'cargo-release'].includes(name));
      assert.equal(id, verified[name].id, 'Environment replaced since approval');
      approvals.push(name);
    }
  }
  assert.deepEqual(
    approvals.sort(),
    ['cargo-release', 'npm-release'],
    'Require both approvals exactly once',
  );
  checkRun();
  assert.equal(read('branches/main').commit.sha, source.commit, 'main moved');
  return {
    operation: 'approval-rehearsal',
    run: id,
    attempt: 1,
    jobs: evidence,
    reviewer: owner.login,
    approvals,
    controls,
    mutations: [],
  };
}

if (import.meta.main) {
  const run = process.env.CORE_REVIEW_RUN_ID;
  runNumber(run);
  const controls = inspectControls(checkSource(), github, undefined, 'PUBLIC');
  console.log(JSON.stringify(verifyApprovals(run, controls), null, 2));
}
