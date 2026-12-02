import { useMemo } from 'react';
import { bindFootballWorkbench, type FootballWorkbenchBinding, type PlayerDataset, type SquadPlanConfig, type SquadPlanKey, type SquadSolution } from '@managerhub/domain';

export type GetFootballWorkbenchBinding = () => Promise<FootballWorkbenchBinding>;

/** Compute the exact binding once per current context, and only on explicit storage actions. */
export function useFootballWorkbenchBinding(dataset: PlayerDataset | null, plan: SquadPlanConfig,
  active: SquadPlanKey, solution: SquadSolution | null): GetFootballWorkbenchBinding | null {
  return useMemo(() => {
    if (!dataset) return null;
    let pending: Promise<FootballWorkbenchBinding> | null = null;
    return () => pending ??= bindFootballWorkbench(dataset, plan, active, solution).catch(error => {
      pending = null;
      throw error;
    });
  }, [dataset, plan, active, solution]);
}
