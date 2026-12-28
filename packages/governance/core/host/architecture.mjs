import { binding, invoke, portable } from './native.mjs';

// Architecture v1 is a data contract. Never execute getters or silently
// discard callback values while encoding an architecture decision.
function call(operation, data) {
  if (!portable(data))
    throw new TypeError('Expected portable architecture data.');
  return invoke(operation, data);
}

export function assessEnvironment(environment) {
  return call(binding.assessEnvironment, { environment });
}

export function assessArchitecture(environment, plan) {
  return call(binding.assessArchitecture, { subject: { environment }, plan });
}

export function reconcileArchitecture(environment, plan) {
  return call(binding.reconcileArchitecture, {
    subject: { environment },
    plan,
  });
}

export function captureArchitectureBaseline(environment, plan, context) {
  return call(binding.captureArchitectureBaseline, {
    subject: { environment },
    plan,
    context,
  });
}

export function compareArchitectureBaselines(before, after) {
  return call(binding.compareArchitectureBaselines, { before, after });
}

export function proposeRemediation(report, context = { version: 1 }) {
  return call(binding.proposeRemediation, { report, context });
}
