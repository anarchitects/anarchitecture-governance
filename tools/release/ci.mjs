// Read-only attribution of the integrated main run. No project installation or build.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { checkSource, repository } from './source.mjs';

export function github(path) {
  return JSON.parse(
    execFileSync('gh', ['api', '--hostname', 'github.com', 'repos/' + repository + '/' + path]),
  );
}

export function inspectCI(source, read = github) {
  const { commit, tree } = source;
  const path = '.github/workflows/ci.yml';
  const runs = read('actions/workflows/ci.yml/runs?event=push&branch=main&head_sha=' + commit);
  assert.equal(runs.total_count, 1, 'Expected one integrated CI run');
  assert.equal(runs.workflow_runs.length, 1);
  const [run] = runs.workflow_runs;
  assert.equal(run.repository.full_name, repository);
  assert.equal(run.head_repository.full_name, repository);
  assert.equal(run.event, 'push');
  assert.equal(run.path, path);
  assert.equal(run.head_branch, 'main');
  assert.equal(run.head_sha, commit);
  const success = (item) => {
    assert.equal(item.status, 'completed');
    assert.equal(item.conclusion, 'success');
  };
  success(run);
  for (const id of [run.id, run.run_attempt]) assert.ok(Number.isSafeInteger(id) && id > 0);
  const route = 'actions/runs/' + run.id;
  const jobs = read(route + '/attempts/' + run.run_attempt + '/jobs');
  assert.equal(jobs.total_count, 1);
  assert.equal(jobs.jobs.length, 1);
  const [job] = jobs.jobs;
  assert.equal(job.run_id, run.id);
  assert.equal(job.run_attempt, run.run_attempt);
  assert.equal(job.head_sha, commit);
  assert.equal(job.name, 'main');
  assert.ok(Number.isSafeInteger(job.id) && job.id > 0);
  success(job);
  for (const name of [
    'Run yarn nx run workspace-checks:test',
    'Verify the affected projects or the full workspace',
  ]) {
    const matches = job.steps.filter((step) => step.name === name);
    assert.equal(matches.length, 1, name);
    success(matches[0]);
  }
  const current = read(route);
  assert.equal(current.id, run.id);
  assert.equal(current.head_sha, commit);
  assert.equal(current.run_attempt, run.run_attempt);
  success(current);
  const branch = read('branches/main');
  assert.equal(branch.commit.sha, commit, 'main moved');
  assert.equal(branch.commit.commit.tree.sha, tree);
  assert.equal(typeof branch.protected, 'boolean');
  return {
    source,
    protected: branch.protected,
    path,
    run: run.id,
    attempt: run.run_attempt,
    job: job.id,
  };
}

export function requireProtected(evidence) {
  assert.equal(evidence.protected, true, 'main is unprotected. Release verification blocked.');
}

if (import.meta.main) {
  const evidence = inspectCI(checkSource());
  console.log(JSON.stringify(evidence, null, 2));
  requireProtected(evidence);
}
