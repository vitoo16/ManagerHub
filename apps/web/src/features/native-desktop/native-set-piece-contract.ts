import { SET_PIECE_ROUTINES, type SetPiecePlan, type SetPieceRoutine } from '@managerhub/domain/set-piece-planning';
import type { SquadSolution } from '@managerhub/domain/squad-optimizer';
import { exactKeys, integer, record, type NativeSourceSelection } from './native-contract';

type Candidate = SetPiecePlan['roles'][number]['candidates'][number];
const fail = (): never => { throw new Error('Malformed native set piece report'); };

export function parseNativeSetPiece(value: unknown, selected: NativeSourceSelection, solution: SquadSolution,
  routine: SetPieceRoutine, preferences: Readonly<Record<string,string>>): SetPiecePlan | null {
  if (!record(value) || !exactKeys(value,['id','clubUid','mode','formation','routine','preferences','plan']) ||
    value.id!==selected.id || value.clubUid!==(selected.context.managedClub?.uid??null) ||
    value.mode!==selected.context.mode || value.formation!==solution.formation || value.routine!==routine ||
    !record(value.preferences) || !exactKeys(value.preferences,Object.keys(preferences)) ||
    !Object.entries(preferences).every(([key,id])=>record(value.preferences)&&value.preferences[key]===id)) return fail();
  if (!solution.complete) return value.plan===null?null:fail();
  const plan=value.plan;
  const profiles=SET_PIECE_ROUTINES[routine].roles;
  const outfield=new Map(solution.lineup.filter(row=>row.slot.position!=='GK').map(row=>[row.playerId,row.name]));
  if (outfield.size!==10 || !record(plan) || !exactKeys(plan,['complete','roles']) ||
    typeof plan.complete!=='boolean' || !Array.isArray(plan.roles) || plan.roles.length!==profiles.length) return fail();
  const assigned=new Set<string>();
  const roles=profiles.map((role,i)=>{
    const row:unknown=(plan.roles as unknown[])[i];
    if (!record(row) || !exactKeys(row,['roleId','candidates','assignmentId']) || row.roleId!==role.id ||
      !Array.isArray(row.candidates) || row.candidates.length>10) return fail();
    const observed=new Set<string>();
    const demands=Object.entries(role.demands);
    const candidates=row.candidates.map((entry:unknown):Candidate=>{
      if (!record(entry) || !exactKeys(entry,['playerId','name','score','evidence']) ||
        typeof entry.playerId!=='string' || typeof entry.name!=='string' || outfield.get(entry.playerId)!==entry.name ||
        observed.has(entry.playerId) || !integer(entry.score,0,100) || !Array.isArray(entry.evidence) ||
        entry.evidence.length!==demands.length) return fail();
      const evidence=demands.map(([attribute,weight],j)=>{
        const item:unknown=(entry.evidence as unknown[])[j];
        if (!record(item) || !exactKeys(item,['attribute','value','weight']) ||
          item.attribute!==attribute || item.weight!==weight || !integer(item.value,1,20)) return fail();
        return item as Candidate['evidence'][number];
      });
      observed.add(entry.playerId);
      return {playerId:entry.playerId,name:entry.name,score:entry.score,evidence};
    });
    if (candidates.some((item,j)=>j>0 && (candidates[j-1]!.score<item.score ||
      (candidates[j-1]!.score===item.score && candidates[j-1]!.playerId.localeCompare(item.playerId,'en')>=0)))) return fail();
    const assignment=row.assignmentId===null?null:candidates.find(c=>c.playerId===row.assignmentId)??fail();
    if (assignment) {
      if (assigned.has(assignment.playerId)) return fail();
      assigned.add(assignment.playerId);
    }
    return {role,candidates,assignment};
  });
  for (const [roleId,id] of Object.entries(preferences)) {
    const row=roles.find(r=>r.role.id===roleId);
    if (!row || !outfield.has(id)) return fail();
    const eligible=row.candidates.some(c=>c.playerId===id);
    if ((row.assignment?.playerId??null)!==(eligible?id:null)) return fail();
  }
  if (plan.complete!==(assigned.size===profiles.length)) return fail();
  return {complete:plan.complete,roles};
}
