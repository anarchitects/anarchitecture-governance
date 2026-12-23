import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { checkStatement, checkVersions, collectReadbacks, reconcile } from './registry.mjs';

const { source, tags, npm, cargo } = JSON.parse(
  readFileSync(new URL('../../docs/community-baseline.json', import.meta.url)),
);

test('rejects channel drift, missing history and conflicting crate readbacks', () => {
  const versions = Object.fromEntries(
    Object.keys(tags)
      .filter((t) => t.startsWith('governance-core@'))
      .map((t) => [t.split('@')[1], {}]),
  );
  const metadata = { name: npm.name, versions, 'dist-tags': npm.distTags };
  const registry = {
    crate: { name: cargo.name, max_version: cargo.maxVersion },
    versions: [{ num: cargo.manifestVersion, checksum: cargo.sha256, yanked: false }],
  };
  const index = [
    { name: cargo.name, vers: cargo.manifestVersion, cksum: cargo.sha256, yanked: false },
  ];
  checkVersions(metadata, registry, index);
  for (const change of [
    (m) => {
      m['dist-tags'].latest = m['dist-tags'].next;
    },
    (m) => {
      delete m.versions['0.0.1'];
    },
    (m) => {
      m.versions['0.4.6'] = {};
    },
    (_, r) => {
      r.versions[0].yanked = true;
    },
    (_, r) => {
      r.versions.push({ ...r.versions[0], num: '0.0.2' });
    },
    (_, r, i) => {
      i[0].cksum = 'wrong';
    },
    (_, r, i) => {
      i.pop();
    },
  ]) {
    const inputs = structuredClone([metadata, registry, index]);
    change(...inputs);
    assert.throws(() => checkVersions(...inputs));
  }
});

test('binds the signed npm statement to its exact version, bytes, source and workflow run', () => {
  const version = '0.4.5';
  const repository = source.repository;
  const bytes = Buffer.from('fixture');
  const ref = 'refs/heads/main';
  const path = '.github/workflows/publish-controller.yml';
  const statement = {
    subject: [
      {
        name: 'pkg:npm/%40anarchitects/governance-core@' + version,
        digest: { sha512: createHash('sha512').update(bytes).digest('hex') },
      },
    ],
    predicateType: 'https://slsa.dev/provenance/v1',
    predicate: {
      buildDefinition: {
        externalParameters: { workflow: { repository, ref, path } },
        resolvedDependencies: [
          {
            uri: 'git+' + repository + '@' + ref,
            digest: { gitCommit: tags['governance-core@' + version].commit },
          },
        ],
      },
      runDetails: { metadata: { invocationId: npm.archives[version].workflowRun } },
    },
  };
  assert.equal(checkStatement(statement, version, bytes), repository + '/' + path + '@' + ref);
  assert.throws(() => checkStatement(statement, version, Buffer.from('changed')));
  assert.throws(() => checkStatement(statement, '0.4.4', bytes));
  for (const change of [
    (p) => {
      p.buildDefinition.externalParameters.workflow.path = 'untrusted.yml';
    },
    (p) => {
      p.buildDefinition.resolvedDependencies[0].digest.gitCommit = source.commit;
    },
    (p) => {
      p.runDetails.metadata.invocationId += '0';
    },
  ]) {
    const copy = structuredClone(statement);
    change(copy.predicate);
    assert.throws(() => checkStatement(copy, version, bytes));
  }
});

test('partial completion never queues a confirmed upload and rejects conflicting or duplicate evidence', () => {
  const crate = { name: cargo.name, sha256: cargo.sha256 };
  const portable = { name: npm.name + '@0.4.5', sha256: npm.archives['0.4.5'].sha256 };
  const units = [crate, portable];
  assert.deepEqual(reconcile(units, []), { completed: [], pending: units.map((u) => u.name) });
  assert.deepEqual(reconcile(units, [crate]), {
    completed: [crate.name],
    pending: [portable.name],
  });
  assert.deepEqual(reconcile(units, [portable, crate]), {
    completed: [crate.name, portable.name],
    pending: [],
  });
  for (const invalid of [
    [crate, crate],
    [{ ...portable, sha256: 'different' }],
    [{ ...crate, name: 'unrelated' }],
  ])
    assert.throws(() => reconcile(units, invalid));
  assert.throws(() => reconcile([crate, crate], []));
});

test('readback retains independently verified units after failure and never retries', async () => {
  const calls = [];
  const units = ['unavailable', 'verified', 'conflicting'].map((name) => ({
    name,
    sha256: 'expected',
    async read() {
      calls.push(name);
      if (name === 'unavailable') throw new Error('inconclusive');
      return name === 'verified' ? 'expected' : 'different';
    },
  }));
  const result = await collectReadbacks(units);
  assert.deepEqual(calls, ['unavailable', 'verified', 'conflicting']);
  assert.deepEqual(result.observations, [{ name: 'verified', sha256: 'expected' }]);
  assert.deepEqual(result.completed, ['verified']);
  assert.deepEqual(result.pending, ['unavailable', 'conflicting']);
  assert.deepEqual(
    result.failures.map((entry) => entry.name),
    result.pending,
  );
});
