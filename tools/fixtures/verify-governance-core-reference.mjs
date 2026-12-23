import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { verifyCoreSurface } from './verify-core-surface.mjs';

const pin = JSON.parse(
  readFileSync(
    new URL(
      '../../packages/governance/core/tests/conformance/v1/release.json',
      import.meta.url,
    ),
    'utf8',
  ),
);
assert.ok(process.argv[2], 'Pass the path to the released npm .tgz');
const archive = readFileSync(process.argv[2]);
assert.equal(
  'sha512-' + createHash('sha512').update(archive).digest('base64'),
  pin.integrity,
);

// Feed the verified bytes to tar. An external file changing after verification
// cannot change the contents that are imported.
const scratch = mkdtempSync(join(tmpdir(), 'governance-core-reference-'));
try {
  execFileSync('tar', ['-xz', '-C', scratch, '-f', '-'], { input: archive });
  const root = join(scratch, 'package');
  const manifest = JSON.parse(readFileSync(join(root, 'package.json'), 'utf8'));
  assert.equal(manifest.name, pin.name);
  assert.equal(manifest.version, pin.version);
  // Node's package self-reference exercises the published root export map.
  const consumer = join(root, 'reference-consumer.mjs');
  writeFileSync(consumer, "export * from '@anarchitects/governance-core';\n", {
    flag: 'wx',
  });
  const core = await import(pathToFileURL(consumer));
  const verified = await verifyCoreSurface(root, manifest, core);
  if (process.argv.includes('--native')) {
    const host = await import('../../packages/governance/core/dist/index.js');
    const { buildGovernanceAssessmentArtifacts } =
      await import('../../packages/governance/core/host/assessment.mjs');
    const { verifyCallbackBoundary } =
      await import('../../packages/governance/core/tests/conformance/callbacks.mjs');
    await verifyCallbackBoundary(
      core,
      host,
      buildGovernanceAssessmentArtifacts,
    );
    console.log(
      'Verified native callback behavior and executable conformance metadata.',
    );
  }
  console.log(
    `${pin.name}@${pin.version}: verified archive, ${verified.exports} root exports and ${verified.cases} cases`,
  );
} finally {
  rmSync(scratch, { recursive: true, force: true });
}
