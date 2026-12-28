// Run only in a read-only job. Install outside the workspace without lifecycle scripts.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { verifyArchitecture } from '../../packages/governance/core/tests/conformance/architecture.mjs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

const [directory, unit = 'pair'] = process.argv.slice(2);
assert.ok(['pair', 'core', 'cli'].includes(unit));
const candidate = resolve(directory);
const packages = JSON.parse(readFileSync(join(candidate, 'inventory.json')));
const work = mkdtempSync(join(tmpdir(), 'npm-consumer-'));
const read = (file) => readFileSync(join(work, file), 'utf8');
const write = (file, data) => writeFileSync(join(work, file), data);
const run = (command, ...args) =>
  execFileSync(command, args, { cwd: work, encoding: 'utf8', timeout: 90000 }).trim();
const spec = (pkg) => pkg.name + '@' + pkg.version;
try {
  write('package.json', '{"private":true,"type":"module"}');
  const inputs =
    unit === 'pair'
      ? ['core', 'cli'].map((key) => join(candidate, key + '.tgz'))
      : [spec(packages[unit])];
  run('npm', 'install', '--ignore-scripts', '--no-audit', '--no-fund', '--save-exact', ...inputs);
  const lock = JSON.parse(read('package-lock.json')).packages;
  for (const key of unit === 'core' ? ['core'] : ['core', 'cli']) {
    const pkg = packages[key];
    const path = 'node_modules/' + pkg.name;
    assert.equal(lock[path].version, pkg.version);
    assert.equal(lock[path].integrity, pkg.repackIntegrity);
    assert.equal(
      createHash('sha256')
        .update(readFileSync(join(candidate, key + '.tgz')))
        .digest('hex'),
      pkg.rehearsalPack,
    );
    const manifest = JSON.parse(read(path + '/package.json'));
    assert.equal(manifest.private, undefined);
    const readme = read(path + '/README.md');
    assert.ok(readme.includes(spec(pkg)));
    if (key === 'core') {
      verifyArchitecture(createRequire(join(work, 'consumer.cjs'))(pkg.name + '/architecture'));
      write('example.mts', readme.split('## Quick Start')[1].split('```ts\n')[1].split('```')[0]);
      write(
        'generation.json',
        readFileSync(
          new URL(
            '../../packages/governance/core/rust/tests/fixtures/generation.json',
            import.meta.url,
          ),
        ),
      );
      write(
        'architecture.mts',
        readme.split('### Architecture assessments in Node')[1].split('```ts\n')[1].split('```')[0],
      );
      for (const flags of [[], ['--no-addons']]) {
        assert.equal(run(process.execPath, ...flags, 'architecture.mts'), '5 0');
        assert.equal(run(process.execPath, ...flags, 'example.mts'), 'package:api\ndependency');
      }
      console.log(spec(pkg), 'passed the Core quick start with and without addons');
      continue;
    }
    const bin = './node_modules/.bin/agov';
    assert.equal(run(bin, '--version'), pkg.version);
    for (const name of ['governance.workspace.json', 'governance.profile.json']) {
      const fixture = readme.split('cat > ' + name + " <<'JSON'\n")[1].split('\nJSON')[0];
      write(name, JSON.stringify(JSON.parse(fixture)));
    }
    const workspace = ['--workspace', 'governance.workspace.json'];
    assert.match(run(bin, 'inspect', ...workspace), /cart/);
    const result = run(
      bin,
      'check',
      ...workspace,
      '--profile',
      'governance.profile.json',
      '--format',
      'json',
    );
    assert.equal(JSON.parse(result).success, true);
    write('check.mts', readme.split('## Public API')[1].split('```ts\n')[1].split('```')[0]);
    assert.equal(run(process.execPath, 'check.mts'), 'true');
    write(
      'callback.mjs',
      `
      import assert from 'node:assert/strict';
      import { runAgovCli, runAgovCheck } from '@anarchitects/governance-cli';
      const output = [];
      const exit = await runAgovCli(['--version'], { stdout: s => output.push(s), stderr: assert.fail });
      assert.equal(exit, 0);
      assert.deepEqual(output, [process.argv[2]]);
      const input = { name: 'memory' };
      const result = await runAgovCheck({
        profilePath: './governance.profile.json', workspaceAdapterInput: input,
        workspaceAdapter: { id: 'memory', loadWorkspace(value) {
          assert.equal(value, input);
          return { workspaceId: value.name, workspaceName: value.name, workspaceRoot: '.',
            nodes: [{ id:'cart', name:'cart', kind:'library', root:'.', path:'.', tags:[],
              classification: {domain:'sales',layer:'model'}, metadata:{} }], relations:[] };
        } }
      });
      assert.equal(result.assessment.workspace.name, input.name);
      assert.equal(result.success, true);
    `,
    );
    run(process.execPath, 'callback.mjs', pkg.version);
    run(process.execPath, '--no-addons', 'callback.mjs', pkg.version);
    console.log(spec(pkg), 'passed agov, JS API, callbacks and injected Node adapter checks');
  }
} finally {
  rmSync(work, { recursive: true, force: true });
}
