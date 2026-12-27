// Read-only reconciliation of the admitted baseline. No registry writes or retries.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync, realpathSync } from 'node:fs';
import { createRequire } from 'node:module';

const baseline = JSON.parse(
  readFileSync(new URL('../../docs/community-baseline.json', import.meta.url)),
);
const { npm, cargo, tags } = baseline;
const hash = (bytes, algorithm = 'sha256', encoding = 'hex') =>
  createHash(algorithm).update(bytes).digest(encoding);
const slsa = 'https://slsa.dev/provenance/v1';

async function download(url) {
  const target = new URL(url);
  assert.ok(
    [
      'https://registry.npmjs.org',
      'https://crates.io',
      'https://index.crates.io',
      'https://static.crates.io',
    ].includes(target.origin),
  );
  const result = await fetch(target, {
    redirect: 'error',
    signal: AbortSignal.timeout(30000),
    headers: { 'User-Agent': 'Anarchitects-Governance-Release-Review/1.0' },
  });
  assert.equal(result.status, 200, `Inconclusive readback of ${url} (HTTP ${result.status})`);
  return Buffer.from(await result.arrayBuffer());
}

export function checkStatement(statement, version, bytes) {
  const tag = 'governance-core@' + version;
  const repository = baseline.source.repository;
  const workflow =
    version === '0.4.4'
      ? { repository, ref: 'refs/tags/' + tag, path: '.github/workflows/publish.yml' }
      : { repository, ref: 'refs/heads/main', path: '.github/workflows/publish-controller.yml' };
  return verifyStatement(statement, version, bytes, {
    workflow,
    project: 'governance-core',
    commit: tags[tag].commit,
    run: npm.archives[version].workflowRun,
  });
}

export function verifyStatement(statement, version, bytes, { workflow, project, commit, run }) {
  const { repository, ref } = workflow;
  assert.equal(statement.predicateType, slsa);
  assert.deepEqual(statement.subject, [
    {
      name: 'pkg:npm/%40anarchitects/' + project + '@' + version,
      digest: { sha512: hash(bytes, 'sha512') },
    },
  ]);
  const { buildDefinition, runDetails } = statement.predicate;
  assert.deepEqual(buildDefinition.externalParameters.workflow, workflow);
  assert.deepEqual(buildDefinition.resolvedDependencies, [
    { uri: 'git+' + repository + '@' + ref, digest: { gitCommit: commit } },
  ]);
  assert.equal(runDetails.metadata.invocationId, run);
  return repository + '/' + workflow.path + '@' + workflow.ref;
}

export function checkVersions(packument, crate, index) {
  checkNpm(packument);
  checkCargo(crate, index);
}

function checkNpm(packument) {
  assert.equal(packument.name, npm.name);
  assert.deepEqual(packument['dist-tags'], npm.distTags);
  assert.deepEqual(
    Object.keys(packument.versions)
      .map((v) => 'governance-core@' + v)
      .sort(),
    Object.keys(tags)
      .filter((t) => t.startsWith('governance-core@'))
      .sort(),
  );
}

function checkCargo(crate, index) {
  assert.equal(crate.crate.name, cargo.name);
  assert.equal(crate.crate.max_version, cargo.maxVersion);
  assert.deepEqual(
    crate.versions.map((v) => [v.num, v.checksum, v.yanked]),
    [[cargo.manifestVersion, cargo.sha256, false]],
  );
  assert.deepEqual(
    index.map((v) => [v.name, v.vers, v.cksum, v.yanked]),
    [[cargo.name, cargo.manifestVersion, cargo.sha256, false]],
  );
}

// Community #809's partial uploads require readback, never a speculative retry.
export function reconcile(expected, observations) {
  assert.ok(expected.length && new Set(expected.map((u) => u.name)).size === expected.length);
  const completed = [],
    pending = [];
  for (const unit of expected) {
    const actual = observations.find((o) => o.name === unit.name);
    if (!actual) pending.push(unit.name);
    else {
      assert.deepEqual(actual, unit, 'Conflicting release evidence for ' + unit.name);
      completed.push(unit.name);
    }
  }
  assert.equal(observations.length, completed.length, 'Unexpected or duplicate observation');
  return { completed, pending };
}

// Keep successful observations even when another registry or verifier fails.
// A missing result never demonstrates absence or authorizes a retry.
export async function collectReadbacks(units) {
  const observations = [];
  const failures = [];
  for (const { name, sha256, read } of units) {
    try {
      const digest = await read();
      assert.equal(digest, sha256, 'Archive digest mismatch');
      observations.push({ name, sha256: digest });
    } catch (error) {
      failures.push({ name, reason: error.message.split('\n')[0] });
    }
  }
  const expected = units.map(({ name, sha256 }) => ({ name, sha256 }));
  return { observations, failures, ...reconcile(expected, observations) };
}

async function readCargo() {
  const crate = JSON.parse(await download('https://crates.io/api/v1/crates/' + cargo.name));
  const index = (await download('https://index.crates.io/an/ar/' + cargo.name))
    .toString()
    .trim()
    .split('\n')
    .map((line) => JSON.parse(line));
  checkCargo(crate, index);
  return hash(await download(cargo.url));
}

export async function readNpm(metadata, version, pin, publication) {
  const cli = realpathSync(execFileSync('which', ['npm'], { encoding: 'utf8' }).trim());
  const sigstore = createRequire(cli)('sigstore');
  const dist = metadata.versions[version].dist;
  assert.equal(dist.tarball, pin.url);
  assert.equal(dist.integrity, pin.integrity);
  assert.equal(dist.attestations.url, pin.attestations);
  const bytes = await download(pin.url);
  assert.equal('sha512-' + hash(bytes, 'sha512', 'base64'), pin.integrity);
  const { attestations } = JSON.parse(await download(pin.attestations));
  const matches = attestations.filter((a) => a.predicateType === slsa);
  assert.equal(matches.length, 1);
  const { bundle } = matches[0];
  const statement = JSON.parse(Buffer.from(bundle.dsseEnvelope.payload, 'base64'));
  const identity = publication
    ? verifyStatement(statement, version, bytes, publication)
    : checkStatement(statement, version, bytes);
  await sigstore.verify(bundle, {
    certificateIssuer: 'https://token.actions.githubusercontent.com',
    certificateIdentityURI: identity,
  });
  return hash(bytes);
}

export async function inspectBaseline() {
  let metadata;
  const results = await collectReadbacks([
    { name: cargo.name, sha256: cargo.sha256, read: readCargo },
    ...Object.entries(npm.archives).map(([version, pin]) => ({
      name: npm.name + '@' + version,
      sha256: pin.sha256,
      async read() {
        metadata ??= download('https://registry.npmjs.org/@anarchitects%2fgovernance-core').then(
          (bytes) => JSON.parse(bytes),
        );
        const packument = await metadata;
        checkNpm(packument);
        return readNpm(packument, version, pin);
      },
    })),
  ]);
  return {
    source: baseline.source.commit,
    checkedAt: new Date(),
    distTags: (await metadata.catch(() => null))?.['dist-tags'] ?? null,
    ...results,
  };
}
if (import.meta.main) {
  const results = await inspectBaseline();
  console.log(JSON.stringify(results, null, 2));
  if (results.pending.length) process.exitCode = 1;
}
