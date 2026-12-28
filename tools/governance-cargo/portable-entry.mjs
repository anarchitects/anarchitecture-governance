// Installed as host/binding.mjs in the portable distribution.
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import * as wasm from './anarchitects_governance_core_napi.js';

const qualified =
  process.platform === 'darwin' &&
  process.arch === 'arm64' &&
  process.version === 'v24.24.0' &&
  Number(process.versions.napi) >= 10 &&
  process.features.require_module;

function load() {
  if (qualified) {
    try {
      return createRequire(import.meta.url)(
        '../bindings/napi/dist/native/governance-core.node',
      );
    } catch (error) {
      if (!['ERR_DLOPEN_FAILED', 'ERR_DLOPEN_DISABLED'].includes(error.code))
        throw error;
    }
  }

  // Select once, before the first call. Never replay a failed operation.
  const binary = new URL(
    './anarchitects_governance_core_napi_bg.wasm',
    import.meta.url,
  );
  wasm.initSync({ module: readFileSync(binary) });
  return { ...wasm };
}

export const binding = load();
