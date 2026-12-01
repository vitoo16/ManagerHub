import { MAX_MATCHDAY_ABSENCES, OPPONENT_LIMIT, type ContingencyStrategy, type OpponentClub, type buildLeadershipCandidates, type buildMatchdayContingency } from '@managerhub/domain/matchday';
import type { FormationId, SquadSolution } from '@managerhub/domain/squad-optimizer';
import { compareSquadScenarios, type SquadPlanKey, type SquadPlanConfig } from '@managerhub/domain/squad-scenarios';
import { exactKeys, integer, record, sameJson, signedId, text, type NativeSourceSelection } from './native-contract';
import { validSolution } from './native-squad-contract';
import {validTrainingFocus} from './native-training-contract';
import {parseStaffBriefing,type StaffBriefingRequest} from './native-staff-briefing-contract';
import type {Briefing} from '@managerhub/domain/staff-briefing';
import type {buildTrainingFocus} from '@managerhub/domain/training-focus';
import type {MatchReviewContext} from '@managerhub/domain/match-review';

export type MatchdayRequest=
  |StaffBriefingRequest
  |{kind:'contingency';plan:SquadPlanConfig;absentIds:readonly string[];strategy:ContingencyStrategy}
  |{kind:'leadership';plan:SquadPlanConfig}
  |{kind:'training';plan:SquadPlanConfig;benchmark:number}
  |{kind:'review';plan:SquadPlanConfig;active:SquadPlanKey}
  |{kind:'opponent_search';query:string}
  |{kind:'opponent';uid:number;formation:FormationId};
export interface MatchdayResults {
  briefing:Briefing;
  contingency:NonNullable<ReturnType<typeof buildMatchdayContingency>>|null;
  leadership:ReturnType<typeof buildLeadershipCandidates>;
  training:ReturnType<typeof buildTrainingFocus>;
  review:MatchReviewContext|null;
  opponent_search:OpponentClub[];
  opponent:{club:OpponentClub;solution:SquadSolution};
}
export type MatchdayRead<K extends MatchdayRequest['kind']>={request:Extract<MatchdayRequest,{kind:K}>;baseline:SquadSolution|null};
const fail=()=>{throw new Error('Malformed native matchday response');};
const rating=(value:unknown)=>value===null||integer(value,1,20);

function validOpponent(value:unknown,selected:NativeSourceSelection):value is OpponentClub {
  return record(value)&&exactKeys(value,['uid','fullName','shortName','playerCount'])&&signedId(value.uid)&&
    value.uid!==selected.context.managedClub!.uid&&text(value.fullName,1024)&&text(value.shortName,1024)&&
    integer(value.playerCount,1,selected.source.database.counts.players-selected.context.managedClub!.playerCount);
}

export function parseNativeMatchday<K extends MatchdayRequest['kind']>(
  value:unknown,selected:NativeSourceSelection,read:MatchdayRead<K>
):MatchdayResults[K];
export function parseNativeMatchday(value:unknown,selected:NativeSourceSelection,read:MatchdayRead<MatchdayRequest['kind']>):MatchdayResults[MatchdayRequest['kind']]{
  const {request,baseline}=read,club=selected.context.managedClub;
  if(!club||!record(value)||!exactKeys(value,['id','mode','clubUid','request','data'])||value.id!==selected.id||
    value.mode!==selected.context.mode||value.clubUid!==club.uid||!sameJson(value.request,request))return fail();
  const data=value.data;
  if(request.kind==='opponent_search'){
    const needle=request.query.trim().toLowerCase();
    if([...needle].length<2||[...request.query].length>128||!Array.isArray(data)||data.length>OPPONENT_LIMIT||
      !data.every((row,i)=>validOpponent(row,selected)&&(i===0||data[i-1].uid<row.uid)&&
        [row.fullName,row.shortName].some(name=>name.toLowerCase().includes(needle))))return fail();
    return data;
  }
  if(request.kind==='opponent'){
    if(!record(data)||!exactKeys(data,['club','solution'])||!validOpponent(data.club,selected)||data.club.uid!==request.uid||
      !validSolution(data.solution,selected,{formation:request.formation,lockedSlots:{},excludedPlayerIds:[]},data.club.playerCount))return fail();
    return {club:data.club,solution:data.solution};
  }
  if(!validSolution(baseline,selected,request.plan,club.playerCount))return fail();
  if(request.kind==='briefing')return parseStaffBriefing(data,selected,request,baseline);
  if(request.kind==='training'&&!integer(request.benchmark,1,20))return fail();
  if(request.kind==='review'&&!['A','B'].includes(request.active))return fail();
  if(!baseline.complete){if(data===null)return null;return fail();}
  if(request.kind==='training'){
    if(!validTrainingFocus(data,baseline,request.benchmark))return fail();
    return data;
  }
  if(request.kind==='review'){
    const source=selected.source;
    const expected:MatchReviewContext={source:'decoded_save',fileName:source.fileName,verification:'provisional',edition:'FM2013',
      build:source.summary?.gameVersion.trim()||`game_db-0x${source.database.gameDbVersion.toString(16)}`,
      saveDate:source.summary?.gameDate??source.database.headerGameDate,
      clubName:club.name,plan:request.active,formation:request.plan.formation,
      intendedLineup:baseline.lineup.map(row=>({slot:row.slot.label,name:row.name}))};
    if(!['A','B'].includes(request.active)||!sameJson(data,expected))return fail();
    return expected;
  }
  if(request.kind==='leadership'){
    if(!record(data)||!exactKeys(data,['rows','candidates','missing'])||!Array.isArray(data.rows)||data.rows.length!==11||
      !data.rows.every((row,i)=>record(row)&&exactKeys(row,['id','name','slot','age','leadership','teamwork'])&&
        row.id===baseline.lineup[i]!.playerId&&row.name===baseline.lineup[i]!.name&&row.slot===baseline.lineup[i]!.slot.label&&
        (row.age===null||integer(row.age,0,1998))&&rating(row.leadership)&&rating(row.teamwork)))return fail();
    const rows=data.rows as NonNullable<MatchdayResults['leadership']>['rows'];
    const candidates=rows.filter(row=>row.leadership!==null&&row.teamwork!==null).sort((a,b)=>
      b.leadership!-a.leadership!||b.teamwork!-a.teamwork!||(a.id<b.id?-1:a.id>b.id?1:0));
    if(!sameJson(data.candidates,candidates)||data.missing!==11-candidates.length)return fail();
    return {rows,candidates,missing:11-candidates.length};
  }
  const absent=new Set(request.absentIds);
  if(!absent.size||absent.size>MAX_MATCHDAY_ABSENCES||absent.size!==request.absentIds.length||
    request.absentIds.some(id=>!baseline.lineup.some(row=>row.playerId===id))||
    !['preserve-slots','reorganize'].includes(request.strategy))return fail();
  const absentRows=baseline.lineup.filter(row=>absent.has(row.playerId));
  const excludedPlayerIds=[...request.plan.excludedPlayerIds,...request.absentIds];
  const locks=request.strategy==='preserve-slots'?baseline.lineup.map(row=>[row.slot.id,row.playerId] as const):Object.entries(request.plan.lockedSlots);
  const alternate={formation:request.plan.formation,lockedSlots:Object.fromEntries(locks.filter(([,id])=>!absent.has(id))),excludedPlayerIds};
  const releasedPins=Object.keys(request.plan.lockedSlots).filter(slot=>absent.has(request.plan.lockedSlots[slot]!)).sort();
  if(!record(data)||!exactKeys(data,['solution','comparison','absent','incoming','releasedPins'])||
    !validSolution(data.solution,selected,alternate,club.playerCount)||!sameJson(data.absent,absentRows)||
    !sameJson(data.comparison,compareSquadScenarios(baseline,data.solution))||!sameJson(data.releasedPins,releasedPins)||
    !sameJson(data.incoming,data.solution.lineup.filter(row=>!baseline.lineup.some(old=>old.playerId===row.playerId))))return fail();
  return data as unknown as NonNullable<MatchdayResults['contingency']>;
}
