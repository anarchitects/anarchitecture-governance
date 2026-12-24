// Maintainer-only readback. The workflow token cannot reliably see bypass lists.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { github, inspectCI, requireProtected } from './ci.mjs';
import { checkSource, repository } from './source.mjs';
import { verifyTagProtection } from './tag-protection.mjs';

export const owner = { login: 'vrxj81', databaseId: 5003361 };
const query = `query {
  repository(owner: "anarchitects", name: "anarchitecture-governance") {
    nameWithOwner databaseId visibility autoMergeAllowed
    defaultBranchRef {
      name target { oid }
      branchProtectionRule {
        pattern requiresApprovingReviews dismissesStaleReviews
        requiresCommitSignatures requiresConversationResolution isAdminEnforced
        requiresStatusChecks requiresStrictStatusChecks requiredStatusChecks { context app { databaseId } }
        allowsForcePushes allowsDeletions restrictsPushes
        bypassPullRequestAllowances(first: 1) { totalCount }
        bypassForcePushAllowances(first: 1) { totalCount }
        pushAllowances(first: 1) {
          totalCount nodes { actor { __typename ... on User { login databaseId } } }
        }
      }
    }
  }
}`;

function readBranch() {
  const result = JSON.parse(
    execFileSync('gh', ['api', '--hostname', 'github.com', 'graphql', '-f', 'query=' + query]),
  );
  assert.equal(result.errors, undefined, 'Incomplete branch readback');
  return result.data.repository;
}

export function verifyMain(repo, commit, expectedVisibility = 'PRIVATE') {
  assert.equal(repo.nameWithOwner, repository);
  assert.equal(repo.databaseId, 1504214098);
  assert.ok(['PRIVATE', 'PUBLIC'].includes(expectedVisibility), 'Unknown visibility expectation');
  assert.equal(
    repo.visibility,
    expectedVisibility,
    'Expected ' + expectedVisibility + ' repository',
  );
  assert.equal(repo.autoMergeAllowed, false, 'Require manual merges');
  const branch = repo.defaultBranchRef;
  assert.equal(branch.name, 'main');
  assert.equal(branch.target.oid, commit, 'main moved');
  const rule = branch.branchProtectionRule;
  assert.equal(rule?.pattern, 'main', 'Expected the main protection rule');
  for (const field of [
    'requiresApprovingReviews',
    'dismissesStaleReviews',
    'requiresCommitSignatures',
    'requiresConversationResolution',
    'isAdminEnforced',
    'requiresStatusChecks',
    'requiresStrictStatusChecks',
    'restrictsPushes',
  ])
    assert.equal(rule[field], true, field);
  assert.equal(rule.allowsForcePushes, false, 'Force pushes');
  assert.equal(rule.allowsDeletions, false, 'Branch deletion');
  assert.equal(rule.bypassPullRequestAllowances.totalCount, 0, 'PR bypass');
  assert.equal(rule.bypassForcePushAllowances.totalCount, 0, 'Force push bypass');
  assert.deepEqual(
    rule.pushAllowances,
    {
      totalCount: 1,
      nodes: [{ actor: { __typename: 'User', ...owner } }],
    },
    'Expected only the approved human updater',
  );
  const checks = rule.requiredStatusChecks.filter((check) => check.context === 'main');
  assert.equal(checks.length, 1, 'Required main context');
  assert.equal(checks[0].app?.databaseId, 15368, 'Require main from GitHub Actions');
  return { commit, visibility: repo.visibility, updater: owner.login, check: checks[0] };
}

export function verifyEnvironment(name, listing, read) {
  assert.equal(listing.total_count, listing.environments.length, 'Incomplete environment list');
  const matches = listing.environments.filter((entry) => entry.name === name);
  assert.equal(matches.length, 1, 'Expected one environment named ' + name);
  const [env] = matches;
  assert.ok(Number.isSafeInteger(env.id) && env.id > 0, 'Missing environment ID');
  assert.equal(env.can_admins_bypass, false, 'Require administrator enforcement');
  assert.deepEqual(
    env.deployment_branch_policy,
    {
      custom_branch_policies: true,
      protected_branches: false,
    },
    'Require selected branches',
  );
  assert.ok(
    env.protection_rules.some((rule) => rule.type === 'branch_policy'),
    'Missing branch protection',
  );
  const reviews = env.protection_rules.filter((rule) => rule.type === 'required_reviewers');
  assert.equal(reviews.length, 1, 'Require reviewer protection');
  const [review] = reviews;
  assert.equal(review.prevent_self_review, false, 'Retain the single-owner dispatch model');
  assert.equal(review.reviewers.length, 1, 'Require one designated reviewer');
  const [entry] = review.reviewers;
  assert.equal(entry.type, 'User');
  assert.equal(entry.reviewer.id, owner.databaseId, 'Reviewer identity');
  assert.equal(entry.reviewer.login, owner.login, 'Reviewer login');
  const policies = read('environments/' + name + '/deployment-branch-policies');
  assert.equal(policies.total_count, 1, 'Require exactly one deployment policy');
  assert.equal(policies.branch_policies.length, 1);
  const [policy] = policies.branch_policies;
  assert.equal(policy.type, 'branch', 'Require a branch selector');
  assert.equal(policy.name, 'main', 'Require main only');
  return { id: env.id, reviewer: owner.login, branch: policy.name };
}

export function inspectControls(
  source,
  read = github,
  branch = readBranch,
  expectedVisibility = 'PRIVATE',
) {
  const verified = {};
  const failures = {};
  function check(name, run) {
    try {
      verified[name] = run();
    } catch (error) {
      failures[name] = error.message.split('\n')[0];
    }
  }
  check('ci', () => {
    const ci = inspectCI(source, read);
    requireProtected(ci);
    return ci;
  });
  check('tags', () => verifyTagProtection(read));
  check('environmentCount', () => {
    const listing = read('environments?per_page=100');
    for (const name of ['npm-release', 'cargo-release']) {
      check(name, () => verifyEnvironment(name, listing, read));
    }
    return listing.total_count;
  });
  // Recheck the integrated revision after the other requests.
  check('main', () => verifyMain(branch(), source.commit, expectedVisibility));
  return { source, expectedVisibility, verified, failures };
}

if (import.meta.main) {
  // Select the expected state explicitly. Never infer it from the live response.
  const args = process.argv.slice(2);
  if (args.length) assert.deepEqual(args, ['--public']);
  const report = inspectControls(
    checkSource(),
    github,
    readBranch,
    args.length ? 'PUBLIC' : 'PRIVATE',
  );
  console.log(JSON.stringify(report, null, 2));
  if (Object.keys(report.failures).length) process.exitCode = 1;
}
