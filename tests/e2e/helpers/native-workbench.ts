import { createHash } from 'node:crypto';
import { expect, type Locator } from '@playwright/test';
import { buildLeadershipCandidates } from '../../../packages/domain/src/matchday';
import { optimizeSquad } from '../../../packages/domain/src/squad-optimizer';
import type { SquadPlanConfig } from '../../../packages/domain/src/squad-scenarios';
import type { PlayerExport } from '../../../packages/domain/src/player-import';
const sha = (raw: string) => createHash('sha256').update(raw).digest('hex');

export function createWorkbenchOracle(sourceSha256: string) {
  const catalogues = new Map<string,string>();
  return (command: string, input: unknown, context: {id:string;clubUid:number}, members: readonly PlayerExport[]) => {
    const args=input as {request:{kind:string;active:string;plan:SquadPlanConfig};expectedRevision?:string;expectedToken?:string|null;
      change?:{action:'save'|'remove';recordId:string;savedAt?:string;value?:unknown}};
    const {kind,active,plan}=args.request;
    const solution=optimizeSquad(members,plan.formation,plan);
    if(!solution.complete)throw 'invalid_query';
    const scope=sha(JSON.stringify(['managerhub.native-workbench.scope.v1',sourceSha256,context.clubUid,active]));
    const lineup=Object.fromEntries(solution.lineup.map(row=>[row.slot.id,row.playerId]));
    const revision=sha(JSON.stringify([scope,plan,lineup]));
    const key=scope+':'+kind;
    let raw=catalogues.get(key)??null;
    let token=raw===null?null:sha(raw);
    if(command==='change_native_workbench'){
      if(args.expectedRevision!==revision||args.expectedToken!==token)throw 'storage_conflict';
      const change=args.change!;
      const library=raw===null?{schema:'managerhub.football-workbench.v1',scope,kind,records:[]}:
        JSON.parse(raw) as {schema:string;scope:string;kind:string;records:{id:string;savedAt:string;revision:string;value:unknown}[]};
      if(change.action==='save')library.records.unshift({id:change.recordId,savedAt:change.savedAt!,revision,value:change.value});
      else library.records=library.records.filter(row=>row.id!==change.recordId);
      raw=JSON.stringify(library);token=sha(raw);catalogues.set(key,raw);
    }
    return {id:context.id,scope,revision,lineup,starterIds:solution.lineup.map(row=>row.playerId),
      leaderIds:buildLeadershipCandidates(members,solution)?.candidates.map(row=>row.id)??[],raw,token};
  };
}
export async function saveWorkbench(panel: Locator) {
  await panel.getByRole('button',{name:'Save workbench snapshot',exact:true}).click();
  await expect(panel.getByRole('region',{name:'Saved workbench snapshots',exact:true}).getByText('Workbench snapshot saved locally.',{exact:true})).toBeVisible();
}
export async function restoreWorkbench(panel: Locator) {
  await panel.getByRole('button',{name:'Restore selected snapshot',exact:true}).click();
  await expect(panel.getByRole('region',{name:'Saved workbench snapshots',exact:true}).getByText('Saved assumptions restored. The original save is unchanged.',{exact:true})).toBeVisible();
}
