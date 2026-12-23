import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import {
  copyFileSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  realpathSync,
  renameSync,
  symlinkSync,
  writeFileSync,
} from 'node:fs';
import { dirname, basename, join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

assert.equal(process.cwd(), resolve(import.meta.dirname, '../..'));
assert.equal(process.version, 'v24.24.0');
const platform = process.platform + '/' + process.arch;
assert.ok(['darwin/arm64', 'linux/x64'].includes(platform));
assert.equal(execFileSync('npm', ['--version'], { encoding: 'utf8' }).trim(), '11.21.3');
const npm = realpathSync(execFileSync('which', ['npm'], { encoding: 'utf8' }).trim());
const bin = resolve('bin');
mkdirSync(bin);
symlinkSync(process.execPath, join(bin, 'node'));
for (const name of readdirSync('ts', { recursive: true })) {
  if (basename(name) === 'fixture.package.json')
    renameSync(join('ts', name), join('ts', dirname(name), 'package.json'));
}
writeFileSync('consumer.mjs', "export * from '@anarchitects/governance-core';\n");
writeFileSync(
  'dbt-adapter.mjs',
  `import { detectDbtProject, loadDbtArtifacts, normalizeDbtArtifacts } from '@anarchitects/governance-adapter-dbt';
export default { id:'qualify-dbt', loadWorkspace(projectDir) {
  const {context}=detectDbtProject({paths:{projectDir}});
  return normalizeDbtArtifacts(context,loadDbtArtifacts(context).artifacts);
}};`,
);
const json = (file, data) => writeFileSync(file, JSON.stringify(data));
for (const [dir, tech] of [
  ['ts', 'typescript'],
  ['dbt', 'dbt'],
]) {
  copyFileSync('profile.json', join(dir, 'governance.profile.json'));
  json(join(dir, 'agov.config.json'), {
    profile: './governance.profile.json',
    adapter:
      dir === 'ts'
        ? '@anarchitects/governance-adapter-typescript'
        : pathToFileURL(resolve('dbt-adapter.mjs')).href,
    extensions: ['@anarchitects/governance-extension-' + tech],
  });
}
mkdirSync('nx-fixture');
json('nx-fixture/nx.json', {});
json('nx-fixture/project.json', {
  name: 'candidate-consumer',
  root: '.',
  targets: {
    health: { executor: '@anarchitects/nx-governance:repo-health', options: { output: 'json' } },
  },
});
const env = {
  HOME: resolve('home'),
  PATH: process.env.PATH,
  NX_DAEMON: 'false',
  NX_ISOLATE_PLUGINS: 'false',
  NX_NO_CLOUD: 'true',
  NX_ANALYTICS: 'false',
  PARITY_PYTHON: process.env.PARITY_PYTHON,
  npm_config_offline: 'true',
};
mkdirSync(env.HOME);
let baseline;
for (const label of [
  'source-baseline',
  'source-candidate',
  'published-baseline',
  'published-candidate',
  'rollback',
]) {
  copyFileSync('locks/' + label + '.json', 'package.json');
  copyFileSync('locks/' + label + '.lock', 'package-lock.json');
  execFileSync(
    process.execPath,
    [
      npm,
      'ci',
      '--offline',
      '--ignore-scripts',
      '--no-fund',
      '--no-audit',
      '--cache',
      resolve('../npm'),
    ],
    { env: { ...env, PATH: bin }, stdio: 'inherit' },
  );
  execFileSync(process.execPath, ['tools/parity/consumers.mjs', label], { env, stdio: 'inherit' });
  const data = JSON.parse(readFileSync(label + '.json'));
  if (label.endsWith('-candidate')) {
    // Match JSON key order against the published implementation on this same host.
    assert.equal(
      JSON.stringify(data),
      JSON.stringify(JSON.parse(readFileSync(label.replace('-candidate', '-baseline') + '.json'))),
    );
  }
  baseline ??= data;
  assert.deepEqual(data, baseline, label);
}
// The published macOS and Linux health objects order their keys differently.
// Compare all selected values and preserve array order across platforms.
const stable = JSON.stringify(baseline, (_, value) =>
  value && typeof value === 'object' && !Array.isArray(value)
    ? Object.fromEntries(
        Object.keys(value)
          .sort()
          .map((key) => [key, value[key]]),
      )
    : value,
);
const digest = createHash('sha256').update(stable).digest('hex');
assert.equal(digest, 'ad46447213aaf3b9c15ed16b3e81747283e1cc76deda24c98add8ec969d3e8b2');
console.log(platform, '5 consumer configurations passed', digest);
