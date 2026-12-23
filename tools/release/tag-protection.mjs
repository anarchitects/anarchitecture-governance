// Private handoff check. The read-only workflow token may not see bypass actors,
// so run separately with the maintainer's authenticated CLI.
import assert from 'node:assert/strict';
import { github } from './ci.mjs';
import { repository } from './source.mjs';

const prefixes = ['governance-core@', 'governance-core-rust@'];
const protections = [
  ['governance-core-tag-history', ['deletion', 'update']],
  ['governance-core-tag-creation-freeze', ['creation']],
];

export function verifyTagProtection(read = github) {
  const rulesets = read('rulesets?includes_parents=false&per_page=100');
  const verified = [];
  for (const [name, types] of protections) {
    const matches = rulesets.filter((rule) => rule.name === name);
    assert.equal(matches.length, 1, 'Expected one repository ruleset named ' + name);
    const { id } = matches[0];
    assert.ok(Number.isSafeInteger(id) && id > 0);
    const rule = read('rulesets/' + id);
    assert.equal(rule.id, id);
    assert.equal(rule.name, name);
    assert.equal(rule.source_type, 'Repository');
    assert.equal(rule.source, repository);
    assert.equal(rule.target, 'tag');
    assert.equal(rule.enforcement, 'active');
    assert.deepEqual(rule.bypass_actors, [], 'Require visible, empty bypass list for ' + name);
    const { include, exclude } = rule.conditions.ref_name;
    assert.deepEqual(exclude, []);
    assert.deepEqual(
      [...include].sort(),
      prefixes.map((prefix) => 'refs/tags/' + prefix + '*').sort(),
    );
    assert.deepEqual(rule.rules.map((r) => r.type).sort(), types);
    verified.push({ id, name, types });
  }
  for (const prefix of prefixes) {
    assert.deepEqual(
      read('git/matching-refs/tags/' + prefix),
      [],
      'Reconcile destination tags for ' + prefix,
    );
  }
  return { repository, verified, prefixes };
}

if (import.meta.main) console.log(JSON.stringify(verifyTagProtection(), null, 2));
