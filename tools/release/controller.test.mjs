import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { inspectCandidate, intakeScope, recoveryReport } from './controller.mjs';
import { namespace } from './review.mjs';
import { comparison, repository, sha256 } from './source.mjs';

const baseline = JSON.parse(readFileSync('docs/community-baseline.json'));
const source = { repository, commit: 'a'.repeat(40), tree: 'b'.repeat(40), comparison };
const ci = {
  source,
  protected: true,
  path: '.github/workflows/ci.yml',
  run: 11,
  attempt: 1,
  job: 22,
};
const npm = JSON.parse(readFileSync('packages/governance/core/package.json'));
npm.version = '0.4.6';
// Keep both manifests on the historical successor to the Community baseline.
const cargo = readFileSync('packages/governance/core/rust/Cargo.toml', 'utf8').replace(
  /^version = ".*"$/m,
  'version = "0.0.2"',
);

function pack(prefix, files) {
  return execFileSync(
    'python3',
    [
      '-I',
      '-c',
      `
import io, json, sys, tarfile
with tarfile.open(fileobj=sys.stdout.buffer, mode="w|gz") as archive:
    for path, content in json.load(sys.stdin).items():
        entry = tarfile.TarInfo(sys.argv[1] + "/" + path)
        data = content.encode()
        entry.size = len(data)
        archive.addfile(entry, io.BytesIO(data))
`,
      prefix,
    ],
    {
      input: JSON.stringify({
        'README.md': 'usage',
        LICENSE: 'license',
        NOTICE: 'notice',
        ...files,
      }),
    },
  );
}

function fixture(t, selected = ['npm', 'cargo']) {
  const temp = mkdtempSync(join(tmpdir(), 'intake-'));
  t.after(() => rmSync(temp, { recursive: true, force: true }));
  const root = join(temp, 'candidate');
  mkdirSync(root);
  const key = join(temp, 'fixture');
  const signers = join(temp, 'allowed');
  execFileSync('ssh-keygen', ['-q', '-t', 'ed25519', '-N', '', '-f', key]);
  writeFileSync(signers, 'vrxj81 ' + readFileSync(key + '.pub'));
  const record = {
    schema: 1,
    operation: 'inspect-core-candidate',
    source: structuredClone(source),
    ci: structuredClone(ci),
    distTags: structuredClone(baseline.npm.distTags),
    packages: {},
    mutations: [],
  };
  const manifest = structuredClone(npm);
  delete manifest.private;
  delete manifest.nx;
  manifest.exports['./architecture'] = {
    types: './dist/architecture.d.ts',
    node: './host/architecture.mjs',
  };
  manifest.exports['.'] = {
    types: manifest.types,
    node: './host/index.mjs',
    default: manifest.main,
  };
  manifest.files.push(
    'host/*.mjs',
    'bindings/napi/dist/native/governance-core.node',
    'NOTICE',
    'host/*.js',
    'host/*.wasm',
  );
  const contents = {
    npm: {
      'package.json': JSON.stringify(manifest),
      'dist/index.js': 'js',
      'dist/index.d.ts': 'types',
      'host/index.mjs': 'entry',
      'host/architecture.mjs': 'architecture',
      'dist/architecture.d.ts': 'types',
      'host/binding.mjs': 'loader',
      'host/anarchitects_governance_core_napi.js': 'glue',
      'host/anarchitects_governance_core_napi_bg.wasm': 'binary',
      'bindings/napi/dist/native/governance-core.node': 'addon',
    },
    cargo: {
      'Cargo.toml': `[package]
name = "anarchitects-governance-core"
version = "0.0.2"
license = "Apache-2.0"
repository = "https://github.com/${repository}"
publish = ["crates-io"]`,
      'Cargo.toml.orig': cargo,
      'src/lib.rs': 'rust',
      'CHANGELOG.md': '## 0.0.2',
      'Cargo.lock': 'lock',
      '.cargo_vcs_info.json': JSON.stringify({
        git: { sha1: source.commit },
        path_in_vcs: 'packages/governance/core/rust',
      }),
    },
  };
  function archive(line, changes = {}) {
    const portable = line === 'npm';
    const version = portable ? '0.4.6' : '0.0.2';
    const { name, manifestVersion: previous } = baseline[line];
    const bytes = pack(portable ? 'package' : name + '-' + version, {
      ...contents[line],
      ...changes,
    });
    writeFileSync(join(root, portable ? 'npm.tgz' : 'cargo.crate'), bytes);
    const unit = {
      name,
      previous,
      version,
      tag: (portable ? 'governance-core@' : 'governance-core-rust@') + version,
      environment: line + '-release',
      sha256: sha256(bytes),
    };
    if (portable)
      Object.assign(unit, {
        channel: 'next',
        integrity: 'sha512-' + createHash('sha512').update(bytes).digest('base64'),
      });
    record.packages[line] = unit;
  }
  for (const line of selected) archive(line);
  function sign(scope = intakeScope) {
    const input = JSON.stringify(record, null, 2) + '\n';
    writeFileSync(join(root, 'record.json'), input);
    writeFileSync(
      join(root, 'record.json.sig'),
      execFileSync('ssh-keygen', ['-Y', 'sign', '-q', '-f', key, '-n', scope], { input }),
    );
  }
  const context = {
    source: () => source,
    manifest: (file) => (file === 'package.json' ? JSON.stringify(npm) : cargo),
    registry: () => ({
      source: baseline.source.commit,
      distTags: baseline.npm.distTags,
      pending: [],
      failures: [],
    }),
    controls: () => ({
      failures: {},
      verified: { ci, main: { visibility: 'PUBLIC', commit: source.commit } },
    }),
  };
  const inspect = () => inspectCandidate(root, signers, context);
  sign();
  return { root, record, archive, contents, context, sign, inspect };
}

test('inspects each signed Core line independently without granting any mutation', async (t) => {
  for (const lines of [['npm'], ['cargo'], ['cargo', 'npm']]) {
    const { root, record, inspect } = fixture(t, lines);
    assert.deepEqual(await inspect(), {
      candidateSha256: sha256(readFileSync(join(root, 'record.json'))),
      packages: record.packages,
      publishable: false,
      mutations: [],
    });
  }
});

test('rejects rehearsal authority, substituted trust, altered scope and extra archives before readback', async (t) => {
  const f = fixture(t, ['npm']);
  let reads = 0;
  f.context.registry = () => {
    reads++;
    throw new Error('unexpected read');
  };
  await assert.rejects(inspectCandidate(f.root, join(f.root, 'npm.tgz'), f.context), /independent/);
  f.sign(namespace);
  await assert.rejects(f.inspect(), /ssh-keygen/);
  f.sign();
  writeFileSync(join(f.root, 'record.json'), JSON.stringify(f.record).replace('next', 'latest'));
  await assert.rejects(f.inspect(), /ssh-keygen/);
  f.record.mutations.push('publish');
  f.sign();
  await assert.rejects(f.inspect(), assert.AssertionError);
  f.record.mutations.pop();
  f.sign();
  writeFileSync(join(f.root, 'npm.tgz'), 'changed');
  await assert.rejects(f.inspect(), /Unexpected package/);
  writeFileSync(join(f.root, 'cargo.crate'), 'unselected');
  await assert.rejects(f.inspect(), /unselected/);
  assert.equal(reads, 0);
});

test('even a valid signature cannot override source, CI, versions, identities, channels or the disabled policy', async (t) => {
  const f = fixture(t);
  const original = structuredClone(f.record);
  for (const change of [
    (r) => (r.operation = 'rehearsal'),
    (r) => (r.source.commit = 'old'),
    (r) => r.ci.attempt++,
    (r) => r.ci.job++,
    (r) => r.mutations.push('publish'),
    (r) => (r.packages.npm.version = '0.4.5'),
    (r) => (r.packages.cargo.version = '0.0.1'),
    (r) => (r.packages.cargo.name = 'other'),
    (r) => (r.packages.npm.channel = 'experimental'),
    (r) => (r.packages.npm.tag = 'other'),
    (r) => (r.packages.npm.integrity = 'wrong'),
    (r) => (r.packages.cargo.environment = 'npm-release'),
    (r) => (r.packages.companion = {}),
    (r) => (r.packages = {}),
    (r) => (r.distTags.latest = '0.4.5'),
  ]) {
    Object.assign(f.record, structuredClone(original));
    change(f.record);
    f.sign();
    await assert.rejects(f.inspect(), change.toString());
  }
});

test('stale controls, moved checkouts and inconclusive registry results block intake', async (t) => {
  const f = fixture(t, ['npm']);
  const initial = { ...f.context };
  for (const change of [
    { controls: () => ({ ...initial.controls(), failures: { tags: 'drift' } }) },
    { registry: () => ({ ...initial.registry(), pending: ['timeout'] }) },
    { registry: () => ({ ...initial.registry(), distTags: { latest: '0.4.6' } }) },
    { manifest: () => JSON.stringify({ ...npm, version: '0.4.5' }) },
  ]) {
    Object.assign(f.context, initial, change);
    await assert.rejects(f.inspect());
  }
  let reads = 0;
  Object.assign(f.context, initial, {
    source: () => (reads++ ? { ...source, commit: 'moved' } : source),
  });
  await assert.rejects(f.inspect(), /Checkout moved/);
});

test('rejects a crates.io archive staged from a private or unrestricted source', async (t) => {
  const f = fixture(t, ['cargo']);
  for (const destination of ['false', 'true', '["other"]']) {
    const manifest = cargo.replace('["crates-io"]', destination);
    f.context.manifest = () => manifest;
    await assert.rejects(f.inspect(), /Wrong Cargo destination/);
  }
});

test('rejects signed archives with missing VCS evidence, unexpected staging or unsafe paths', async (t) => {
  const f = fixture(t);
  const manifest = JSON.parse(f.contents.npm['package.json']);
  for (const [line, changes] of [
    ['cargo', { '.cargo_vcs_info.json': undefined }],
    ['cargo', { 'CHANGELOG.md': undefined }],
    ['cargo', { '.cargo_vcs_info.json': '{"git":{"dirty":true}}' }],
    ['cargo', { 'Cargo.toml.orig': cargo + '\n' }],
    ['cargo', { 'Cargo.toml': f.contents.cargo['Cargo.toml'].replace('["crates-io"]', 'true') }],
    [
      'cargo',
      {
        '.cargo_vcs_info.json': JSON.stringify({
          git: { sha1: source.commit, dirty: true },
          path_in_vcs: 'packages/governance/core/rust',
        }),
      },
    ],
    [
      'cargo',
      {
        'Cargo.toml.orig':
          f.contents.cargo['Cargo.toml.orig'] + '\n[build-dependencies]\nother="1"\n',
      },
    ],
    ['npm', { 'package.json': JSON.stringify(npm) }],
    ['npm', { 'package.json': JSON.stringify({ ...manifest, dependencies: { other: '1' } }) }],
    ['npm', { 'host/index.mjs': undefined }],
    ['npm', { 'host/anarchitects_governance_core_napi_bg.wasm': undefined }],
    ['npm', { '../outside': 'escape' }],
    ['npm', { 'README.md': undefined }],
  ]) {
    f.archive(line, changes);
    f.sign();
    await assert.rejects(f.inspect(), /inspect-archive.py/);
    f.archive(line);
  }
});

test('retains a verified unit after timeout or conflict and never queues a retry', async (t) => {
  const candidate = await fixture(t).inspect();
  const { candidateSha256, packages } = candidate;
  const [a, b] = Object.values(packages).map((unit) => ({ candidateSha256, ...unit }));
  for (const [done, missing] of [
    [a, b],
    [b, a],
  ]) {
    assert.deepEqual(recoveryReport(candidate, [done]), {
      candidateSha256,
      completed: [done.name],
      pending: [missing.name],
      conflicts: [],
      mutations: [],
    });
    for (const bad of [
      [missing, missing],
      [{ ...missing, candidateSha256: 'stale' }],
      [{ ...missing, sha256: 'other' }],
      [{ ...missing, version: 'other' }],
    ]) {
      assert.deepEqual(recoveryReport(candidate, [done, ...bad]), {
        candidateSha256,
        completed: [done.name],
        pending: [],
        conflicts: [missing.name],
        mutations: [],
      });
    }
  }
  assert.deepEqual(recoveryReport(candidate, [b, a]).completed, [a.name, b.name]);
  assert.throws(() => recoveryReport(candidate, [{ name: 'unrelated' }]));
});
