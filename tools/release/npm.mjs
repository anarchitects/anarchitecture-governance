// One paired preparation. Each publication checks its own tag and predecessor.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { github } from './ci.mjs';
import { readNpm } from './registry.mjs';
import { git, repository, sha256 } from './source.mjs';

const [phase, dir, selected] = process.argv.slice(2);
const preparing = phase === 'prepare';
const verifying = phase === 'verify';
assert.ok(
  preparing ? !selected : ['check', 'verify'].includes(phase) && ['core', 'cli'].includes(selected),
);
const read = (file) => readFileSync(join(dir, file));
const inventory = JSON.parse(read('inventory.json'));
const sha = git('rev-parse', 'HEAD');
const repo = 'https://github.com/' + repository;
const workflow = '.github/workflows/publish-npm.yml';
const run = process.env.PREPARATION || process.env.GITHUB_RUN_ID;
assert.match(run, /^\d+$/);
assert.equal(sha, process.env.GITHUB_SHA);
const lines = [
  'Run ' + repo + '/actions/runs/' + run,
  'Source ' + sha,
  'Tree ' + git('rev-parse', 'HEAD^{tree}'),
  'Node ' + process.version + ' npm ' + execFileSync('npm', ['-v'], { encoding: 'utf8' }).trim(),
  'Channel latest. Preserve next. Publish each package only under its own signed tag.',
  'Inventory ' + sha256(read('inventory.json')),
];
if (!verifying) {
  const branch = github('branches/main');
  assert.ok(branch.protected && branch.commit.sha === sha);
  for (const name of ['ci', 'compatibility']) {
    const runs = github(
      'actions/workflows/' + name + '.yml/runs?event=push&branch=main&head_sha=' + sha,
    );
    assert.equal(runs.total_count, 1);
    const [job] = runs.workflow_runs;
    assert.equal(job.head_sha, sha);
    assert.equal(job.conclusion, 'success');
    lines.push(name + ' ' + job.html_url + '/attempts/' + job.run_attempt);
  }
  for (const path of [workflow, 'yarn.lock', 'Cargo.lock', 'nx.json'])
    lines.push(path + ' ' + sha256(readFileSync(path)));
}

const old = {
  core: { latest: '0.4.4', next: '0.4.6' },
  cli: { latest: '0.6.1', next: '0.6.5' },
};
const baseline = JSON.parse(readFileSync('docs/community-baseline.json'));
for (const key of ['core', 'cli']) {
  const { name, version, rehearsalPack, repackIntegrity } = inventory[key];
  const project = 'governance-' + key;
  const root = 'packages/governance/' + (key === 'core' ? 'core' : 'cli-js');
  const source = JSON.parse(readFileSync(root + '/package.json'));
  assert.equal(name, '@anarchitects/' + project);
  assert.equal(source.name, name);
  assert.equal(source.version, version);
  assert.match(version, /^0\.\d+\.\d+$/);
  if (key === 'cli')
    assert.equal(source.dependencies[inventory.core.name], '^' + inventory.core.version);
  const bytes = read(key + '.tgz');
  assert.equal(sha256(bytes), rehearsalPack);
  assert.equal('sha512-' + createHash('sha512').update(bytes).digest('base64'), repackIntegrity);
  const tag = project + '@' + version;
  const published = (key === 'core' && selected === 'cli') || (verifying && key === selected);
  const url = 'https://registry.npmjs.org/@anarchitects%2f' + project;
  const response = await fetch(url, { redirect: 'error', signal: AbortSignal.timeout(30000) });
  assert.equal(response.status, 200);
  const metadata = await response.json();
  assert.equal(metadata.name, name);
  const current = old[key].latest;
  const currentIntegrity =
    key === 'core'
      ? baseline.npm.archives[current].integrity
      : 'sha512-Xb4FbE1BdLPGH/Qj+2n7xtRLL2MUe3hybTQXyTIkuLmDKF0+o9x3bI0Raq9rkrvuNwIvw4MgYBf+7w04qZ1BWw==';
  assert.equal(metadata.versions[current].dist.integrity, currentIntegrity);
  const previous = old[key].next;
  const previousIntegrity =
    key === 'core'
      ? 'sha512-CgbInSQdgLIuRQvSxajMueMc5X2kh/PhOnA6P7juvU2mmHF+NoKyQY5/mxqo2To53JoG4OiLRa7i7JTmwFIibg=='
      : 'sha512-KMNeH15Vm8pAtQkrvgn8sJ66ZRibNMYeJiim6wlOWoFgYux4qwflaNXaPcO2cNoKkTJsdu1qr74gOKH8QO3tlQ==';
  assert.equal(metadata.versions[previous].dist.integrity, previousIntegrity);
  const versions =
    key === 'core'
      ? Object.keys(baseline.tags)
          .filter((t) => t.startsWith('governance-core@'))
          .map((t) => t.split('@')[1])
      : '0.0.1 0.0.2 0.0.3 0.0.4 0.1.0 0.1.1 0.2.0 0.2.1 0.2.2 0.3.0 0.3.1 0.4.0 0.5.0 0.6.0 0.6.1'.split(
          ' ',
        );
  versions.push(previous);
  assert.ok(!versions.includes(version));
  if (published) versions.push(version);
  assert.deepEqual(Object.keys(metadata.versions).sort(), versions.sort());
  const after = { ...old[key], latest: version };
  assert.deepEqual(metadata['dist-tags'], published ? after : old[key]);
  if (published) {
    assert.equal(metadata.versions[version].dist.integrity, repackIntegrity);
    assert.ok(!metadata.versions[version].deprecated);
  } else {
    assert.equal(
      (await fetch(url + '/' + version, { redirect: 'error', signal: AbortSignal.timeout(30000) }))
        .status,
      404,
    );
  }
  if (preparing) assert.deepEqual(github('git/matching-refs/tags/' + tag), []);
  lines.push(
    'Tag ' + tag,
    name + ' ' + JSON.stringify(old[key]) + ' -> ' + JSON.stringify(after),
    'Previous latest ' + current + ' ' + currentIntegrity,
    'Preserved next ' + previous + ' ' + previousIntegrity,
    'Changelog ' + sha256(readFileSync(root + '/CHANGELOG.md')),
    key + '.tgz ' + rehearsalPack + ' ' + repackIntegrity,
  );
  if (verifying && key === selected) {
    const result = await readNpm(
      metadata,
      version,
      {
        url: 'https://registry.npmjs.org/' + name + '/-/' + project + '-' + version + '.tgz',
        integrity: repackIntegrity,
        attestations: 'https://registry.npmjs.org/-/npm/v1/attestations/@anarchitects%2f' + tag,
      },
      {
        project,
        commit: sha,
        workflow: { repository: repo, ref: 'refs/heads/main', path: workflow },
        run: repo + '/actions/runs/' + process.env.GITHUB_RUN_ID + '/attempts/1',
      },
    );
    assert.equal(result, rehearsalPack);
    console.log('Verified registry archive, latest channel and signed provenance for', tag, result);
  }
}
const record = lines.join('\n') + '\n';
if (preparing) writeFileSync(join(dir, 'release.txt'), record, { flag: 'wx' });
else if (!verifying)
  assert.equal(read('release.txt').toString(), record, 'Candidate or release inputs changed');
