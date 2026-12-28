import {
  assessEnvironment,
  assessArchitecture,
  captureArchitectureBaseline,
  compareArchitectureBaselines,
  reconcileArchitecture,
  proposeRemediation,
  type Environment,
  type ArchitecturePlan,
  type BaselineContext,
} from '../src/architecture.js';

declare const environment: Environment;
declare const plan: ArchitecturePlan;
declare const context: BaselineContext;
assessEnvironment(environment);
const snapshot = captureArchitectureBaseline(environment, plan, context);
compareArchitectureBaselines(snapshot, snapshot);
const report = reconcileArchitecture(environment, plan);
if ('coverage' in report) {
  const total: number = report.coverage.total;
  const mode: 'advisory' = proposeRemediation(report).mode;
  void [total, mode];
}
// @ts-expect-error A lightweight assessment lacks reconciliation evidence.
proposeRemediation(assessArchitecture(environment, plan));
// @ts-expect-error Only v1 plans are accepted.
reconcileArchitecture(environment, { ...plan, version: 2 });
