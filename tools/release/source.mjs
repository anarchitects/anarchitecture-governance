import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';

export const repository = 'anarchitects/anarchitecture-governance';
export const git = (...args) => execFileSync('git', args, { encoding: 'utf8' }).trim();
export const sha256 = (bytes) => createHash('sha256').update(bytes).digest('hex');

// Johan accepted the integrated #12 merge for the first calculation only.
// The digest covers the original annotated tag IDs, commits and #809 receipts.
export const comparison = {
  commit: '174292171fb45e52e2ca4243e942af0058d3930d',
  tree: 'fa6b708a325046ec87a63372319c2b71e886a1fc',
  baselineSha256: '48589bda1aa5932dfc6f4f54d54dc1a3f0aa0c3a791950cd604d8106f879b0bc',
};

export function checkSource(run = git) {
  const commit = run('rev-parse', 'HEAD');
  assert.equal(run('rev-parse', '--is-shallow-repository'), 'false');
  assert.equal(run('rev-parse', comparison.commit + '^{tree}'), comparison.tree);
  run('merge-base', '--is-ancestor', comparison.commit, commit);
  assert.equal(sha256(readFileSync('docs/community-baseline.json')), comparison.baselineSha256);
  assert.equal(
    run('tag', '--list', 'governance-core@*', 'governance-core-rust@*'),
    '',
    'Reconcile destination release refs before continuing',
  );
  return { repository, commit, tree: run('rev-parse', commit + '^{tree}'), comparison };
}
