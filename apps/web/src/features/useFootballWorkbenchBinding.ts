import { useMemo } from 'react';
import { bindFootballWorkbench, type FootballWorkbenchBinding, type PlayerDataset, type SquadPlanConfig, type SquadPlanKey, type SquadSolution } from '@managerhub/domain';

import type { NativeSourceSelection } from './native-desktop/native-contract';
import type { NativeWorkbenchBinding } from './native-desktop/native-workbench-storage';

export type GetFootballWorkbenchBinding = (() => Promise<FootballWorkbenchBinding>) | NativeWorkbenchBinding;

/** Compute the exact binding once per current context, and only on explicit storage actions. */
export function useFootballWorkbenchBinding(dataset: PlayerDataset | null, plan: SquadPlanConfig,
  active: SquadPlanKey, solution: SquadSolution | null, native?: NativeSourceSelection | null): GetFootballWorkbenchBinding | null {
  return useMemo(() => {
    if (native) return solution?.complete && native.context.managedClub ? {selected:native,plan,active,solution} : null;
    if (!dataset) return null;
    let pending: Promise<FootballWorkbenchBinding> | null = null;
    return () => pending ??= bindFootballWorkbench(dataset, plan, active, solution).catch(error => {
      pending = null;
      throw error;
    });
  }, [dataset, plan, active, solution, native]);
}
