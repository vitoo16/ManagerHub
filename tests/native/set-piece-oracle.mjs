import { planSetPieceRoles } from '../../packages/domain/src/set-piece-planning.ts';

export function nativeSetPieceOracle(roster, solution, routine, preferences) {
  const plan=planSetPieceRoles(roster,solution,routine,preferences);
  return plan && {
    complete:plan.complete,
    roles:plan.roles.map(({role,candidates,assignment})=>({roleId:role.id,candidates,assignmentId:assignment?.playerId??null}))
  };
}
