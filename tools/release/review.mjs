// Rebuild the expected message locally. Never accept proposed actions, source,
// trust roots or executable instructions from the supplied signature.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, realpathSync, writeFileSync } from 'node:fs';
import { isAbsolute, sep } from 'node:path';
import { inspectCI, requireProtected } from './ci.mjs';
import { checkSource, git, sha256 } from './source.mjs';

export const namespace = 'anarchitecture-governance-rehearsal';
export function verifyReview(bytes, signers, signature) {
  verifyDetached(bytes, signers, signature, namespace);
}

export function verifyDetached(bytes, signers, signature, scope) {
  assert.ok(
    signers && signature && isAbsolute(signers) && isAbsolute(signature),
    'Supply absolute allowed-signers and signature paths',
  );
  const trust = realpathSync(signers);
  assert.ok(
    !trust.startsWith(realpathSync('.') + sep),
    'Keep trusted signers outside the checkout',
  );
  execFileSync(
    'ssh-keygen',
    ['-Y', 'verify', '-f', trust, '-I', 'vrxj81', '-n', scope, '-s', signature],
    { input: bytes, stdio: ['pipe', 'pipe', 'pipe'] },
  );
}

function prepare() {
  const clean = () => assert.equal(git('status', '--porcelain'), '', 'Clean checkout required');
  clean();
  const source = checkSource();
  const read = (tool, ...args) =>
    execFileSync(tool, args, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'] }).trim();
  execFileSync(process.execPath, ['tools/release/continuity.mjs', 'unchanged'], {
    stdio: 'inherit',
  });
  const pack = JSON.parse(read('python3', 'tools/release/rehearse.py', '--inventory'));
  assert.equal(pack.dirty, false);
  assert.equal(pack.checkout, source.commit);
  assert.equal(pack.publishable, false);
  const { npm, cargo } = JSON.parse(readFileSync('docs/community-baseline.json'));
  assert.deepEqual(
    pack.inputs.map(({ name, version }) => [name, version]),
    [
      [npm.name, npm.manifestVersion],
      [cargo.name, cargo.manifestVersion],
    ],
  );
  const record = {
    schema: 1,
    source,
    pack,
    selected: [],
    mutations: [],
    distTags: npm.distTags,
    toolchain: {
      host: process.platform + '-' + process.arch,
      node: process.version,
      nx: JSON.parse(readFileSync('node_modules/nx/package.json')).version,
      yarn: read('yarn', '--version'),
      npm: read('npm', '--version'),
      cargo: read('cargo', '-V'),
      rustc: read('rustc', '-Vv'),
      python: read('python3', '-V'),
      sdk: read('xcrun', '--sdk', 'macosx', '--show-sdk-version'),
    },
    locks: Object.fromEntries(
      ['Cargo.lock', 'yarn.lock'].map((path) => [path, sha256(readFileSync(path))]),
    ),
    ci: null,
  };
  if (process.env.CORE_REVIEW_MAIN === '1') {
    record.ci = inspectCI(source);
    requireProtected(record.ci);
  } else assert.equal(process.env.CORE_REVIEW_MAIN, undefined);
  clean();
  assert.deepEqual(checkSource(), source);
  return Buffer.from(JSON.stringify(record, null, 2) + '\n');
}

if (import.meta.main) {
  const bytes = prepare();
  const digest = sha256(bytes);
  if (process.argv[2] === 'verify') {
    verifyReview(bytes, process.env.CORE_REVIEW_SIGNERS, process.env.CORE_REVIEW_SIGNATURE);
    console.log('Verified private rehearsal only', digest);
  } else {
    assert.equal(process.argv[2], 'prepare');
    mkdirSync('dist/release-review', { recursive: true });
    const output = 'dist/release-review/' + digest + '.json';
    if (existsSync(output)) assert.ok(bytes.equals(readFileSync(output)));
    else writeFileSync(output, bytes, { flag: 'wx', mode: 0o600 });
    console.log('Unsigned private rehearsal', output);
  }
}
