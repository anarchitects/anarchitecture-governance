// The harness lives here. All product entry points resolve from the clean npm install.
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { join, sep } from 'node:path';
import { verifyArchitecture } from '../../../packages/governance/core/tests/conformance/architecture.mjs';

const consumer = createRequire(join(process.cwd(), 'package.json'));
const core = '@anarchitects/governance-core';
const root = consumer.resolve(core + '/package.json');
const local = join(process.cwd(), 'node_modules') + sep;
assert.ok(root.startsWith(local));
assert.ok(consumer.resolve('@anarchitects/governance-cli').startsWith(local));
let instantiated = false;
const Instance = WebAssembly.Instance;
WebAssembly.Instance = new Proxy(Instance, {
  construct(target, args) {
    const instance = Reflect.construct(target, args);
    instantiated = true;
    return instance;
  },
});
const api = consumer(core + '/architecture');
WebAssembly.Instance = Instance;
const native = Object.keys(consumer.cache).some((p) => p.endsWith('governance-core.node'));
assert.notEqual(native, instantiated, 'Expected exactly one loaded Core backend');
const backend = native ? 'node-api' : 'wasm';
assert.equal(backend, process.argv[2]);
verifyArchitecture(api);
const { runAgovCli } = consumer('@anarchitects/governance-cli');
const outputs = [];
assert.equal(
  await runAgovCli(['--version'], { stdout: (s) => outputs.push(s), stderr: assert.fail }),
  0,
);
assert.deepEqual(outputs, [process.argv[3]]);
console.log(backend);
