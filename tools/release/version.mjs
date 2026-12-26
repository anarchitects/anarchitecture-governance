// Only the disposable copy may materialize an Nx preview.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { ReleaseClient } from 'nx/release';

assert.equal(process.cwd(), process.env.CORE_REHEARSAL);
assert.equal(execFileSync('git', ['remote'], { encoding: 'utf8' }).trim(), '');
assert.equal(execFileSync('git', ['branch', '--show-current'], { encoding: 'utf8' }).trim(), '');
const [project, output] = process.argv.slice(2);
const rust = project === 'governance-core-rust';
assert.ok(rust || project === 'governance-core');
const root = 'packages/governance/core' + (rust ? '/rust' : '');
const config = JSON.parse(readFileSync('nx.json')).release;
assert.deepEqual(config.projects, []);
assert.equal(config.projectsRelationship, 'independent');
assert.equal(config.version.adjustSemverBumpsForZeroMajorVersion, true);
assert.equal(config.version.conventionalCommits, true);
const client = new ReleaseClient(
  {
    ...config,
    projects: [project],
    releaseTag: { pattern: '{projectName}@{version}' },
    version: {
      ...config.version,
      updateDependents: 'auto',
      preserveMatchingDependencyRanges: false,
      ...(rust
        ? { versionActions: resolve('tools/release/cargo-version-actions.cjs') }
        : { versionActionsOptions: { skipLockFileUpdate: true } }),
    },
    changelog: {
      projectChangelogs: {
        file: '{projectRoot}/CHANGELOG.md',
        createRelease: false,
        renderOptions: {
          versionTitleDate: false,
          applyUsernameToAuthors: false,
          commitReferences: false,
        },
      },
    },
  },
  true,
);
const options = {
  projects: [project],
  gitCommit: false,
  gitPush: false,
  gitTag: false,
  stageChanges: false,
};
const diff = () => execFileSync('git', ['diff', '--binary', 'HEAD']);
if (rust)
  execFileSync('cargo', ['metadata', '--frozen', '--format-version', '1'], {
    stdio: ['ignore', 'ignore', 'pipe'],
  });
const before = diff();
const { projectsVersionData: versionData } = await client.releaseVersion({
  ...options,
  dryRun: true,
});
assert.deepEqual(Object.keys(versionData), [project]);
const { currentVersion, newVersion } = versionData[project];
const manifest = root + (rust ? '/Cargo.toml' : '/package.json');
const read = (file) => readFileSync(file, 'utf8');
const readVersion = () =>
  rust ? read(manifest).match(/^version = "([^"]+)"$/m)[1] : JSON.parse(read(manifest)).version;
assert.equal(readVersion(), currentVersion);
assert.equal(
  execFileSync('git', ['rev-parse', 'refs/tags/' + project + '@' + currentVersion + '^{commit}'], {
    encoding: 'utf8',
  }).trim().length,
  40,
);
const notes = async (dryRun) => {
  const result = await client.releaseChangelog({ ...options, versionData, dryRun });
  return result.projectChangelogs[project].contents.trim() + '\n';
};
const changelog = newVersion ? await notes(true) : '';
assert.deepEqual(diff(), before);
if (newVersion) {
  const applied = await client.releaseVersion({ ...options, dryRun: false });
  assert.deepEqual(applied.projectsVersionData, versionData);
  assert.equal(readVersion(), newVersion);
  if (rust) {
    // Keep exact Core pins resolvable in this detached preview only.
    // Earlier revisions may predate a consumer or its registry pin.
    for (const consumer of ['cli', 'runtime', 'dbt']) {
      const manifestPath = 'packages/governance/' + consumer + '/Cargo.toml';
      if (!existsSync(manifestPath)) continue;
      const pin = 'anarchitects-governance-core = { path = "../core/rust", version = "=';
      const text = read(manifestPath);
      if (text.includes(pin)) {
        assert.ok(text.includes(pin + currentVersion + '" }'));
        writeFileSync(manifestPath, text.replace(pin + currentVersion, pin + newVersion));
      }
    }
    const beforeLock = read('Cargo.lock');
    execFileSync('cargo', ['metadata', '--offline', '--format-version', '1'], {
      stdio: ['ignore', 'ignore', 'pipe'],
    });
    execFileSync('cargo', ['metadata', '--frozen', '--format-version', '1'], {
      stdio: ['ignore', 'ignore', 'pipe'],
    });
    const previous = 'name = "anarchitects-governance-core"\nversion = "' + currentVersion + '"';
    assert.ok(beforeLock.includes(previous));
    assert.equal(
      read('Cargo.lock'),
      beforeLock.replace(previous, previous.replace(currentVersion, newVersion)),
    );
  }
  assert.equal(await notes(false), changelog);
  assert.ok(readFileSync(root + '/CHANGELOG.md', 'utf8').includes(changelog.trim()));
}
writeFileSync(output, JSON.stringify({ currentVersion, newVersion, changelog }), { flag: 'wx' });
