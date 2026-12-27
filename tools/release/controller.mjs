// First handoff only. The controller can inspect a proposed candidate. It has
// no publisher, mutation mode, workflow binding or mechanism to retry a unit.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { lstatSync, readFileSync, readdirSync, realpathSync } from 'node:fs';
import { isAbsolute, join, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { inspectControls } from './controls.mjs';
import { inspectBaseline, reconcile } from './registry.mjs';
import { verifyDetached } from './review.mjs';
import { checkSource, git, repository, sha256 } from './source.mjs';

export const intakeScope = 'anarchitecture-governance-intake';
const baseline = JSON.parse(
  readFileSync(new URL('../../docs/community-baseline.json', import.meta.url)),
);
const lines = {
  npm: { project: 'governance-core', file: 'npm.tgz', manifest: 'package.json' },
  cargo: { project: 'governance-core-rust', file: 'cargo.crate', manifest: 'rust/Cargo.toml' },
};

function selectedUnit(line, unit, archive, source, manifest) {
  const { project } = lines[line];
  const { name, manifestVersion: previous } = baseline[line];
  const { version } = unit;
  // Nx chooses the version. Independently guard the existing zero-major lines.
  const [, minor, patch] = previous.split('.').map(Number);
  assert.ok(
    [`0.${minor}.${patch + 1}`, `0.${minor + 1}.0`].includes(version),
    'Expected a new zero-major version',
  );
  const expected = {
    name,
    previous,
    version,
    tag: project + '@' + version,
    environment: line + '-release',
    sha256: sha256(archive),
  };
  if (line === 'npm') {
    assert.ok(
      Object.hasOwn(baseline.npm.distTags, unit.channel) && typeof unit.channel === 'string',
    );
    expected.channel = unit.channel;
    expected.integrity = 'sha512-' + createHash('sha512').update(archive).digest('base64');
  }
  assert.deepEqual(unit, expected, 'Unexpected package, tag, archive or channel');
  // The trusted controller supplies the parser, source manifest and destination.
  // Pass the same buffer we hashed. No path or command comes from the record.
  execFileSync(
    'python3',
    [
      '-I',
      fileURLToPath(new URL('./inspect-archive.py', import.meta.url)),
      line,
      name,
      version,
      source.commit,
      'https://github.com/' + repository,
      manifest,
    ],
    { input: archive, stdio: 'pipe', env: { PATH: process.env.PATH } },
  );
  return expected;
}

function readFile(directory, file) {
  const path = join(directory, file);
  assert.ok(lstatSync(path).isFile(), 'Expected a regular file');
  return readFileSync(path);
}

// Tests supply independent snapshots in place of the trusted checkout and live reads.
export async function inspectCandidate(directory, signers, context) {
  assert.ok(isAbsolute(directory) && isAbsolute(signers));
  const root = realpathSync(directory);
  assert.ok(!realpathSync(signers).startsWith(root + sep), 'Signer trust must be independent');
  const bytes = readFile(root, 'record.json');
  const signature = join(root, 'record.json.sig');
  assert.ok(lstatSync(signature).isFile());
  verifyDetached(bytes, signers, signature, intakeScope);
  const record = JSON.parse(bytes);
  assert.ok(
    bytes.equals(Buffer.from(JSON.stringify(record, null, 2) + '\n')),
    'Ambiguous record encoding',
  );
  assert.equal(record.operation, 'inspect-core-candidate');
  const selected = Object.keys(record.packages);
  assert.ok(
    selected.length && selected.every((line) => Object.hasOwn(lines, line)),
    'Unexpected selection',
  );
  const files = ['record.json', 'record.json.sig', ...selected.map((line) => lines[line].file)];
  assert.deepEqual(readdirSync(root).sort(), files.sort(), 'Missing or unselected artifact');
  const source = context.source();
  const { ci, packages: proposed, ...intent } = record;
  assert.deepEqual(intent, {
    schema: 1,
    operation: 'inspect-core-candidate',
    source,
    distTags: baseline.npm.distTags,
    mutations: [],
  });
  assert.deepEqual(ci.source, source);
  assert.equal(ci.protected, true);
  const packages = {};
  for (const line of selected) {
    const { file, manifest } = lines[line];
    packages[line] = selectedUnit(
      line,
      proposed[line],
      readFile(root, file),
      source,
      context.manifest(manifest),
    );
  }
  const history = await context.registry();
  assert.deepEqual(history.pending, [], 'Incomplete or changed registry history');
  assert.deepEqual(history.failures, []);
  assert.equal(history.source, baseline.source.commit);
  assert.deepEqual(history.distTags, baseline.npm.distTags);
  const { verified, failures } = context.controls(source);
  assert.deepEqual(failures, {}, 'Protected source or environment check failed');
  assert.equal(verified.main.visibility, 'PUBLIC');
  assert.equal(verified.main.commit, source.commit);
  assert.deepEqual(ci, verified.ci, 'CI evidence changed');
  assert.deepEqual(context.source(), source, 'Checkout moved');
  return { candidateSha256: sha256(bytes), packages, publishable: false, mutations: [] };
}

// Only independently verified observations belong here. Missing readback
// (including a timeout) is inconclusive. An observation never queues work.
export function recoveryReport(candidate, observations) {
  const expected = Object.values(candidate.packages).map((unit) => ({
    candidateSha256: candidate.candidateSha256,
    ...unit,
  }));
  const completed = [],
    pending = [],
    conflicts = [];
  for (const observation of observations)
    assert.ok(
      expected.some((unit) => unit.name === observation.name),
      'Unexpected observation',
    );
  for (const unit of expected) {
    const matches = observations.filter((item) => item.name === unit.name);
    try {
      const result = reconcile([unit], matches);
      completed.push(...result.completed);
      pending.push(...result.pending);
    } catch (error) {
      if (!(error instanceof assert.AssertionError)) throw error;
      conflicts.push(unit.name);
    }
  }
  return {
    candidateSha256: candidate.candidateSha256,
    completed,
    pending,
    conflicts,
    mutations: [],
  };
}

if (import.meta.main) {
  assert.equal(process.argv.length, 2, 'No execution modes');
  const { CORE_INTAKE_DIR, CORE_INTAKE_SIGNERS } = process.env;
  assert.ok(
    CORE_INTAKE_DIR && CORE_INTAKE_SIGNERS,
    'Supply CORE_INTAKE_DIR and CORE_INTAKE_SIGNERS',
  );
  const result = await inspectCandidate(CORE_INTAKE_DIR, CORE_INTAKE_SIGNERS, {
    source() {
      assert.equal(git('status', '--porcelain'), '', 'Clean trusted checkout required');
      return checkSource();
    },
    // Preserve the final newline for the exact Cargo.toml.orig comparison.
    manifest: (file) =>
      execFileSync('git', ['show', 'HEAD:packages/governance/core/' + file], { encoding: 'utf8' }),
    registry: inspectBaseline,
    controls: (source) => inspectControls(source, undefined, undefined, 'PUBLIC'),
  });
  console.log(JSON.stringify(result, null, 2));
}
