// Node subpath declarations. Rust validates the nested v1 wire records.
type Value = null | boolean | number | string | Document | readonly Value[];
type Document = { readonly [key: string]: Value };

export interface Environment {
  version: 1;
  id: string;
  asOf: string;
  inventories: readonly Document[];
  links: readonly Document[];
  requirements: readonly Document[];
}

export interface ArchitecturePlan {
  version: 1;
  mappings: readonly Document[];
  expectations: readonly Document[];
}

export interface BaselineContext {
  baseline: {
    id: string;
    revision: string;
    approvalId: string;
    environmentId: string;
    ruleVersion: string;
  };
  extensions: Record<string, string>;
  failures?: Record<string, string>;
}

export interface RemediationContext {
  version: 1;
  annotations?: Record<
    string,
    {
      reference: string;
      owner?: string;
      impact?: readonly string[];
      weight?: number;
      architectureReview?: string;
    }
  >;
  constraints?: readonly { before: string; after: string; reason: string }[];
}

export type InvalidSubject = { status: 'invalid'; diagnostics: Document[] };
export type Outcome = Document & {
  expectation: Document & { id: string };
  status:
    | 'satisfied'
    | 'violated'
    | 'partial'
    | 'unverified'
    | 'not-applicable'
    | 'waived';
};

export interface Assessment {
  version: 1;
  environmentId: string;
  asOf: string;
  mappings: Document[];
  outcomes: Outcome[];
  findings: Outcome[];
}

export interface Reconciliation extends Assessment {
  ruleVersion: string;
  coverage: Document & { total: number };
  sources: Document[];
  localSnapshots: Document[];
}

export interface ArchitectureBaseline {
  version: 1;
  asOf: string;
  context: BaselineContext;
  report: (Reconciliation & { environment: Environment }) | null;
}

export declare function assessEnvironment(environment: Environment):
  | InvalidSubject
  | {
      status: 'covered' | 'unverified' | 'not-assessed';
      diagnostics: Document[];
      environment: Environment;
      assessments: Document[];
      coverage: Document[];
    };
export declare function assessArchitecture(
  environment: Environment,
  plan: ArchitecturePlan,
): Assessment | InvalidSubject;
export declare function reconcileArchitecture(
  environment: Environment,
  plan: ArchitecturePlan,
): Reconciliation | InvalidSubject;
export declare function captureArchitectureBaseline(
  environment: Environment,
  plan: ArchitecturePlan,
  context: BaselineContext,
): ArchitectureBaseline;
export declare function compareArchitectureBaselines(
  before: ArchitectureBaseline,
  after: ArchitectureBaseline,
): Document & {
  version: 1;
  status: 'changed' | 'unchanged' | 'incomplete';
  changes: Document[];
  localComparisons: Document[];
};
export declare function proposeRemediation(
  report: Reconciliation,
  context?: RemediationContext,
): Document & {
  version: 1;
  mode: 'advisory';
  proposals: (Document & { id: string; findingIds: string[] })[];
  steps: Document[];
  diagnostics: Document[];
};
