import { createHash } from 'node:crypto';
import { expect, type Locator } from '@playwright/test';
import { buildLeadershipCandidates } from '../../../packages/domain/src/matchday';
import { optimizeSquad } from '../../../packages/domain/src/squad-optimizer';
import type { SquadPlanConfig } from '../../../packages/domain/src/squad-scenarios';
import { bindFootballWorkbench } from '../../../packages/domain/src/football-workbench-library';
import type { PlayerDataset, PlayerExport } from '../../../packages/domain/src/player-import';
const sha = (raw: string) => createHash('sha256').update(raw).digest('hex');

export function createWorkbenchOracle(sourceSha256: string, legacyDataset?: PlayerDataset) {
  const catalogues = new Map<string,string>();
  return async (command: string, input: unknown, context: {id:string;clubUid:number}, members: readonly PlayerExport[]) => {
    const args=input as {request:{kind:string;active:'A'|'B';plan:SquadPlanConfig};expectedRevision?:string;expectedToken?:string|null;
      change?:{action:'save'|'remove'|'import'|'import_legacy';expectedLegacyRevision?:string;recordId?:string;savedAt?:string;value?:unknown;archive?:string}};
    const {kind,active,plan}=args.request;
    const solution=optimizeSquad(members,plan.formation,plan);
    if(!solution.complete)throw 'invalid_query';
    const scope=sha(JSON.stringify(['managerhub.native-workbench.scope.v1',sourceSha256,context.clubUid,active]));
    const lineup=Object.fromEntries(solution.lineup.map(row=>[row.slot.id,row.playerId]));
    const revision=sha(JSON.stringify([scope,plan,lineup]));
    const legacyProof=async()=>{
      if(!legacyDataset||legacyDataset.clubFilterUid!==context.clubUid)throw 'invalid_query';
      return bindFootballWorkbench(legacyDataset,plan,active,optimizeSquad(legacyDataset.players,plan.formation,plan));
    };
    if(command==='read_native_workbench_legacy_binding'){
      const legacy=await legacyProof();
      return {id:context.id,scope,revision,legacyScope:legacy.scope,legacyRevision:legacy.revision};
    }
    const key=scope+':'+kind;
    let raw=catalogues.get(key)??null;
    let token=raw===null?null:sha(raw);
    if(command==='change_native_workbench'){
      if(args.expectedRevision!==revision||args.expectedToken!==token)throw 'storage_conflict';
      const change=args.change!;
      const library=raw===null?{schema:'managerhub.football-workbench.v1',scope,kind,records:[]}:
        JSON.parse(raw) as {schema:string;scope:string;kind:string;records:{id:string;savedAt:string;revision:string;value:unknown}[]};
      if(change.action==='save')library.records.unshift({id:change.recordId!,savedAt:change.savedAt!,revision,value:change.value});
      else if(change.action==='remove')library.records=library.records.filter(row=>row.id!==change.recordId);
      else {
        const archive=JSON.parse(change.archive!);
        const legacy=change.action==='import_legacy'?await legacyProof():null;
        if(legacy&&legacy.revision!==change.expectedLegacyRevision)throw 'storage_conflict';
        if(archive.storage!==(legacy?'browser':'native')||archive.kind!==kind||archive.sha256!==sha(JSON.stringify([archive.schema,archive.storage,archive.kind,archive.raw])))throw 'invalid_query';
        const incoming=JSON.parse(archive.raw) as typeof library;
        if(incoming.scope!==(legacy?.scope??scope)||incoming.kind!==kind)throw 'invalid_query';
        for(const original of incoming.records) {
          if(legacy&&original.revision!==legacy.revision)continue;
          const record=legacy?{...original,revision}:original;
          const old=library.records.find(row=>row.id===record.id);
          if(old&&JSON.stringify(old)!==JSON.stringify(record))throw 'storage_conflict';
          if(!old)library.records.push(record);
        }
        if(library.records.length>12)throw 'storage_limit';
      }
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
