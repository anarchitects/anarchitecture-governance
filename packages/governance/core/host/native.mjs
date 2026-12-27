import { createRequire } from 'node:module';
import { types } from 'node:util';
export const binding = createRequire(import.meta.url)(
  '../bindings/napi/dist/native/governance-core.node',
);

// Select the implementation before encoding. A fallback never replays a
// callback. Accessors, custom serializers and cyclic objects stay in JS.
export function portable(value, ancestors = new Set()) {
  if (typeof value === 'string') return value.isWellFormed();
  if (value === null || typeof value === 'boolean') return true;
  if (typeof value === 'number')
    return Number.isFinite(value) && !Object.is(value, -0);
  if (typeof value !== 'object' || types.isProxy(value) || ancestors.has(value))
    return false;
  const array = Array.isArray(value);
  const prototype = Object.getPrototypeOf(value);
  if (
    prototype !== (array ? Array.prototype : Object.prototype) &&
    prototype !== null
  )
    return false;
  ancestors.add(value);
  const descriptors = Object.getOwnPropertyDescriptors(value);
  const keys = Reflect.ownKeys(descriptors);
  const result =
    (!array || keys.length === value.length + 1) &&
    keys.every((key) => {
      if (array && key === 'length') return true;
      const field = descriptors[key];
      return (
        typeof key === 'string' &&
        key.isWellFormed() &&
        (!array || (String(key >>> 0) === key && Number(key) < value.length)) &&
        field.enumerable &&
        'value' in field &&
        portable(field.value, ancestors)
      );
    });
  ancestors.delete(value);
  return result;
}

export function stage(operation, data, fallback) {
  if (!portable(data)) return fallback();
  return invoke(operation, data);
}

export function invoke(operation, data) {
  try {
    return JSON.parse(operation(JSON.stringify(data)));
  } catch (error) {
    if (error.code === 'InvalidArg') throw new TypeError(error.message);
    throw error;
  }
}

// Inspect the envelope without invoking getters or walking callback registries.
export function dataRecord(value) {
  if (!value || typeof value !== 'object' || types.isProxy(value)) return false;
  const prototype = Object.getPrototypeOf(value);
  return (
    (prototype === Object.prototype || prototype === null) &&
    Object.values(Object.getOwnPropertyDescriptors(value)).every(
      (field) => 'value' in field,
    )
  );
}
