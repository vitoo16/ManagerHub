import {composeStaffBriefing,type Briefing} from '@managerhub/domain/staff-briefing';
import type {SquadSolution} from '@managerhub/domain/squad-optimizer';
import type {SquadPlanConfig,SquadPlanKey} from '@managerhub/domain/squad-scenarios';
import {canonicalScenario,type TacticalScenario} from '@managerhub/domain/tactical-scenarios';
import {exactKeys,integer,record,sameJson,text,type NativeSourceSelection} from './native-contract';

export interface StaffBriefingRequest {
  readonly kind:'briefing';
  readonly plan:SquadPlanConfig;
  readonly active:SquadPlanKey;
  readonly scenario:TacticalScenario;
}

/** Only compact counts from the selected club; no player or hidden game facts. */
export function parseStaffBriefing(data:unknown,selected:NativeSourceSelection,request:StaffBriefingRequest,baseline:SquadSolution):Briefing {
  const fail=():never=>{throw new Error('Malformed native staff briefing');};
  const club=selected.context.managedClub;
  if(!club||!['A','B'].includes(request.active)||
    !sameJson(request.scenario,canonicalScenario(request.scenario,request.plan.formation))||
    !record(data)||!exactKeys(data,['clubName','cautions','noScoredCandidate','oneScoredCandidate','prospects','prospectsWithFit','unknownAge','contracts'])||
    !text(data.clubName,1024)||(baseline.complete?!integer(data.cautions,0,16):data.cautions!==null)||
    data.noScoredCandidate!==baseline.diagnostics.filter(row=>row.scoredCandidates===0).length||
    data.oneScoredCandidate!==baseline.diagnostics.filter(row=>row.scoredCandidates===1).length||
    !integer(data.prospects,0,club.playerCount)||!integer(data.unknownAge,0,club.playerCount-data.prospects)||
    !integer(data.prospectsWithFit,0,data.prospects))return fail();
  const total=club.playerCount,contracts=data.contracts;
  if(!record(contracts)||!exactKeys(contracts,['knownWage','missingWage','missingExpiry','expiringWithinYear','expired'])||
    !integer(contracts.missingWage,0,total)||!integer(contracts.knownWage,0,(total-contracts.missingWage)*2_147_483_647)||
    !integer(contracts.missingExpiry,0,total)||!integer(contracts.expired,0,total-contracts.missingExpiry)||
    !integer(contracts.expiringWithinYear,0,total-contracts.missingExpiry-contracts.expired))return fail();
  const source=selected.source;
  const gameDate=source.summary?.gameDate??source.database.headerGameDate;
  if(gameDate===null&&contracts.missingExpiry!==total)return fail();
  return composeStaffBriefing({
    source:'decoded_save',fileName:source.fileName,edition:'FM2013',
    build:source.summary?.gameVersion.trim()||`game_db-0x${source.database.gameDbVersion.toString(16)}`,
    verification:'provisional',gameDate,clubName:data.clubName,plan:request.active,formation:request.plan.formation
  },{
    cautions:data.cautions as number|null,noScoredCandidate:data.noScoredCandidate as number,
    oneScoredCandidate:data.oneScoredCandidate as number,prospects:data.prospects,
    prospectsWithFit:data.prospectsWithFit,unknownAge:data.unknownAge,
    contracts:{knownWage:contracts.knownWage,missingWage:contracts.missingWage,missingExpiry:contracts.missingExpiry,
      expiringWithinYear:contracts.expiringWithinYear,expired:contracts.expired}
  });
}
