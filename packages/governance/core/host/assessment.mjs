import { createRequire } from 'node:module';
import { types } from 'node:util';
import {
  evaluateGovernancePolicies as evaluateInJs,
  evaluateCoreBuiltInPolicyViolations as evaluateContextInJs,
  buildGovernanceWorkspace as normalizeInJs,
  normalizeGovernanceGraph as graphInJs,
} from '../dist/index.js';
import {
  assessmentStages as js,
  runAssessment,
} from '../dist/assessment-runtime.js';

const binding = createRequire(import.meta.url)(
  '../bindings/napi/dist/native/governance-core.node',
);

// Select the implementation before encoding. A fallback never replays a
// callback. Accessors, custom serializers and cyclic objects stay in JS.
function portable(value, ancestors = new Set()) {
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

function stage(operation, data, fallback) {
  if (!portable(data)) return fallback();
  return invoke(operation, data);
}

function invoke(operation, data) {
  try {
    return JSON.parse(operation(JSON.stringify(data)));
  } catch (error) {
    if (error.code === 'InvalidArg') throw new TypeError(error.message);
    throw error;
  }
}

// The normalizer carries these fields through by reference. Use local handles
// so Rust can select winning subjects without cloning a caller's evidence.
const carried = [
  'metadata',
  'capabilities',
  'diagnostics',
  'extensions',
  'tags',
  'classification',
  'ownership',
  'perspective',
  'source',
  'evidence',
  'authority',
  'confidence',
];

function mapGraphRecords(input, map) {
  const copy = map(input);
  for (const key of ['nodes', 'relations']) {
    if (Array.isArray(copy[key])) copy[key] = copy[key].map(map);
  }
  return copy;
}

const nodeText = ['kind', 'name', 'technology', 'sourceSystem', 'root', 'path'];

function validGraph(nodes, relations) {
  return (
    Array.isArray(nodes) &&
    Array.isArray(relations) &&
    nodes.every(
      (n) =>
        typeof n?.id === 'string' &&
        nodeText.every((key) => n[key] == null || typeof n[key] === 'string'),
    ) &&
    relations.every(
      (r) =>
        typeof r?.sourceNodeId === 'string' &&
        typeof r.targetNodeId === 'string' &&
        (r.kind == null || typeof r.kind === 'string') &&
        (r.id == null || typeof r.id === 'string'),
    )
  );
}

function normalize(input, graphOnly) {
  const fallback = graphOnly ? graphInJs : normalizeInJs;
  // For malformed or JS-only inputs, keep the published coercion/error and
  // property-access behavior, including Map's object-key identity.
  if (!input || !portable(input)) return fallback(input);
  const nodes = input.nodes ?? input.workspace?.nodes ?? [];
  const relations = input.relations ?? input.workspace?.relations ?? [];
  if (!validGraph(nodes, relations)) return fallback(input);
  if (
    !graphOnly &&
    [
      input.workspaceId ?? input.workspace?.id,
      input.workspaceName ?? input.workspace?.name,
      input.workspaceRoot ?? input.workspace?.root,
    ].some((value) => value != null && typeof value !== 'string')
  )
    return fallback(input);
  const references = [];
  const encode = (record) => {
    const copy = { ...record };
    for (const key of carried) {
      if (copy[key] != null && typeof copy[key] === 'object') {
        copy[key] = { ref: references.push(copy[key]) - 1 };
      }
    }
    return copy;
  };
  const wire = mapGraphRecords(
    graphOnly ? { nodes, relations } : input,
    encode,
  );
  if (!graphOnly && input.workspace)
    wire.workspace = mapGraphRecords(input.workspace, encode);
  const result = JSON.parse(
    binding.assessmentWorkspace(
      JSON.stringify({ workspaceAdapterResult: wire }),
    ),
  );
  const graph = graphOnly
    ? { nodes: result.nodes, relations: result.relations }
    : result;
  return mapGraphRecords(graph, (record) => {
    const copy = { ...record };
    for (const key of carried) {
      if (Number.isInteger(copy[key]?.ref))
        copy[key] = references[copy[key].ref];
    }
    return copy;
  });
}

export function normalizeGovernanceGraph(input) {
  return normalize(input, true);
}

export function buildGovernanceWorkspace(input) {
  return normalize(input, false);
}

// Inspect the envelope without invoking getters or walking callback registries.
function dataRecord(value) {
  if (!value || typeof value !== 'object' || types.isProxy(value)) return false;
  const prototype = Object.getPrototypeOf(value);
  return (
    (prototype === Object.prototype || prototype === null) &&
    Object.values(Object.getOwnPropertyDescriptors(value)).every(
      (field) => 'value' in field,
    )
  );
}

function policyStage(operation, workspace, profile, fallback, present) {
  const data = { workspace, profile };
  // Prebuilt workspaces bypass normalization. JS rules may throw on a
  // missing metadata object where JSON indexing would silently yield null.
  if (
    !workspace ||
    !profile ||
    !portable(data) ||
    !Array.isArray(profile.layers) ||
    !profile.ownership ||
    !validGraph(workspace.nodes, workspace.relations) ||
    workspace.nodes.some((node) => node.metadata == null) ||
    workspace.relations.some(
      (relation) =>
        relation.metadata == null || typeof relation.id !== 'string',
    )
  )
    return fallback();
  const result = invoke(operation, data);
  return present ? present(result, profile) : result;
}

// The previously JS-only callers expose a different property order from
// the original native exports. Restore that layout and borrowed arrays without
// deciding which rules apply or changing the order of findings.
function presentJsViolations(violations, profile) {
  const layer = profile.rules?.['layer-boundary']?.options;
  const targets =
    layer?.allowedDependencies ?? profile.allowedLayerDependencies;
  const prefixes = profile.rules?.['tag-convention']?.options?.allowedPrefixes;
  let order = layer?.layers;
  return violations.map(
    ({ id, ruleId, subjectId, details, recommendation, ...fields }) => {
      const result = { id, ruleId, subjectId, ...fields };
      if (details) {
        if ('dependencyType' in details) {
          const {
            dependencyType,
            allowedTargets,
            order: layers,
            ...boundary
          } = details;
          result.details = { ...boundary, dependencyType };
          if (allowedTargets)
            result.details.allowedTargets =
              targets?.[details.sourceLayer] ?? allowedTargets;
          if (layers) result.details.order = order ??= layers;
        } else if ('nodeName' in details) {
          result.details = { nodeName: details.nodeName, ...details };
        } else {
          result.details = details;
          if (details.allowedPrefixes && prefixes)
            details.allowedPrefixes = prefixes;
        }
      }
      result.recommendation = recommendation;
      return result;
    },
  );
}

function needsJsApplication(records) {
  return (
    records != null &&
    (types.isProxy(records) || !Array.isArray(records) || records.length > 0)
  );
}

const nativeStages = {
  ...js,
  resolveWorkspace(input) {
    if (input.workspace || !input.workspaceAdapterResult)
      return js.resolveWorkspace(input);
    return buildGovernanceWorkspace(input.workspaceAdapterResult);
  },
  assessPolicy(input, workspace) {
    // Let the JS exception applicator retain the original records. Only the
    // built-in evaluator needs to cross the binding in this case.
    if (
      needsJsApplication(input.exceptions) ||
      needsJsApplication(input.conformanceFindings)
    )
      return js.assessPolicy(
        input,
        workspace,
        evaluateCoreBuiltInPolicyViolations,
      );
    return policyStage(binding.assessPolicy, workspace, input.profile, () =>
      js.assessPolicy(input, workspace),
    );
  },
  coreSignals(input, workspace, application) {
    // Derived conformance signals retain the finding's nested metadata values.
    if (application.activeConformanceFindings.length)
      return js.coreSignals(input, workspace, application);
    return stage(
      binding.assessmentSignals,
      {
        workspace,
        profile: input.profile,
        ...(input.graphSnapshot && { graphSnapshot: input.graphSnapshot }),
        application,
      },
      () => js.coreSignals(input, workspace, application),
    );
  },
  mergeSignals(...groups) {
    const signals = groups.flat();
    if (!portable(signals)) return js.mergeSignals(...groups);
    const indices = JSON.parse(
      binding.mergeAssessmentSignals(JSON.stringify({ signals })),
    );
    return indices.map((index) => signals[index]);
  },
  measurements(input) {
    return stage(binding.assessmentMeasurements, input, () =>
      js.measurements(input),
    );
  },
  finishAssessment(
    input,
    workspace,
    application,
    violations,
    signals,
    measurements,
  ) {
    const fallback = () =>
      js.finishAssessment(
        input,
        workspace,
        application,
        violations,
        signals,
        measurements,
      );
    const report = stage(
      binding.finishAssessment,
      {
        profile: input.profile,
        application,
        signals,
        measurements,
        violations: violations.map(({ ruleId }) => ({ ruleId })),
        ...(input.warnings && { warnings: input.warnings }),
        ...(input.includeTopSignals !== undefined && {
          includeTopSignals: input.includeTopSignals,
        }),
      },
      () => null,
    );
    if (!report) return fallback();
    report.workspace = workspace;
    report.signals = signals;
    report.measurements = measurements;
    report.violations = violations;
    if (input.assessmentExtensions)
      report.extensions = { ...input.assessmentExtensions };
    return { assessment: report, recommendations: [...report.recommendations] };
  },
};

export function buildGovernanceAssessmentArtifacts(input) {
  return runAssessment(input, dataRecord(input) ? nativeStages : js);
}

export function evaluateCoreBuiltInPolicyViolations(context) {
  return evaluateContext(context, presentJsViolations);
}

function evaluateContext(context, present) {
  if (!dataRecord(context)) return evaluateContextInJs(context);
  return policyStage(
    binding.evaluatePolicies,
    context.workspace,
    context.profile,
    () => evaluateContextInJs(context),
    present,
  );
}

export function evaluateGovernancePolicies(
  workspaceOrContext,
  suppliedProfile,
) {
  if (types.isProxy(workspaceOrContext))
    return evaluateInJs(workspaceOrContext, suppliedProfile);
  return evaluateContext(
    'workspace' in workspaceOrContext
      ? workspaceOrContext
      : { workspace: workspaceOrContext, profile: suppliedProfile },
  );
}

export const calculateGovernanceMetrics = nativeStages.measurements;
export const mergeGovernanceSignals = nativeStages.mergeSignals;
