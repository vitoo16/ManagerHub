import type { DevelopmentScenario, evaluateDevelopmentScenario, planDevelopmentPriorities } from '@managerhub/domain';
import type { DevelopmentLibraryStorage } from './development-library-storage';
import type { RcaDisclosure } from './AbilityBudgetView';

type Result = NonNullable<ReturnType<typeof evaluateDevelopmentScenario>>;
export interface DevelopmentViewResult extends Pick<Result, 'model' | 'rows' | 'rejected' | 'familiarity' | 'feasibility' |
  'advisoryRcaBefore' | 'advisoryRcaAfter' | 'advisoryRcaDelta' | 'advisoryExceedsPa' | 'changes'> {
  readonly before: Pick<Result['before'], 'score' | 'coverage'>;
  readonly after: Pick<Result['after'], 'score' | 'coverage'>;
  readonly rcaBefore: RcaDisclosure | null;
  readonly rcaAfter: RcaDisclosure | null;
}
export type DevelopmentPair = Readonly<Record<'A' | 'B', DevelopmentScenario>>;
export type DevelopmentResults = Readonly<Record<'A' | 'B', DevelopmentViewResult | null>>;
export type DevelopmentAllocation = NonNullable<ReturnType<typeof planDevelopmentPriorities>>;
export interface DevelopmentBackend {
  library: DevelopmentLibraryStorage;
  evaluate: (scenarios: DevelopmentPair) => Promise<DevelopmentResults>;
  prioritize: (scenario: DevelopmentScenario, points: number) => Promise<DevelopmentAllocation | null>;
}
