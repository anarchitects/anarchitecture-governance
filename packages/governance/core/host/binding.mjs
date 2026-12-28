import { createRequire } from 'node:module';
export const binding = createRequire(import.meta.url)(
  '../bindings/napi/dist/native/governance-core.node',
);
