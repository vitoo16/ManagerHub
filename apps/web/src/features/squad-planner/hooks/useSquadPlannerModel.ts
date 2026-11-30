import { useSquadPlanActions } from './useSquadPlanActions';
import { useMemo, type Dispatch, type SetStateAction } from 'react';
import {
  declaredPositions, optimizeSquad,
  type PlayerDataset, type SquadPlanKey, type SquadPlans, type SquadSolution
} from '@managerhub/domain';

type Inputs = {
  dataset: PlayerDataset | null;
  plans: SquadPlans;
  setPlans: Dispatch<SetStateAction<SquadPlans>>;
  active: SquadPlanKey;
  setActive: Dispatch<SetStateAction<SquadPlanKey>>;
};

export function useSquadPlannerModel({ dataset, plans, setPlans, active, setActive }: Inputs) {
  const plan = plans[active];

  // Keep the two optimizer results independent: editing Plan A must not rerun Plan B.
  const solutionA = useMemo(
    () => dataset ? optimizeSquad(dataset.players, plans.A.formation, plans.A) : null,
    [dataset?.players, plans.A]
  );
  const solutionB = useMemo(
    () => dataset ? optimizeSquad(dataset.players, plans.B.formation, plans.B) : null,
    [dataset?.players, plans.B]
  );
  const solutions = useMemo(
    () => solutionA && solutionB ? { A: solutionA, B: solutionB } : null,
    [solutionA, solutionB]
  );
  const solution: SquadSolution | null = active === 'A' ? solutionA : solutionB;
  const unknownPositions = useMemo(
    () => dataset?.players.filter(player => declaredPositions(player.position).size === 0).length ?? 0,
    [dataset?.players]
  );

  const actions = useSquadPlanActions({setPlans, active, setActive});

  return useMemo(() => ({ plan, solution, solutions, unknownPositions, ...actions }),
    [plan, solution, solutions, unknownPositions, actions]);
}
