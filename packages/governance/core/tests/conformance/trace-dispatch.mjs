import assert from 'node:assert/strict';

// Trace each call independently. A process-wide trace could pass even if the
// direct exports silently fall back and only the assessment uses the addon.
export async function traceDispatch(binding, names, run) {
  const calls = [];
  const originals = {};
  if (binding) {
    for (const name of names) {
      originals[name] = binding[name];
      binding[name] = (...args) => {
        calls.push(name);
        return originals[name](...args);
      };
    }
  }
  try {
    await run((...expected) =>
      assert.deepEqual(calls.splice(0), binding ? expected : []),
    );
  } finally {
    if (binding) Object.assign(binding, originals);
  }
}
