import { FORMATIONS, type FormationId, type SquadSolution } from '@managerhub/domain/squad-optimizer';
import { ROLE_PROFILES } from '@managerhub/domain/football-role-registry';
import type { ScoredRole, ScoutClubScenario, ScoutSlotNeed, SquadContributionAssessment, PlayerExport } from '@managerhub/domain';
import { exactKeys, integer, record, signedId, text, type NativeSourceSelection } from './native-contract';
import { validRole } from './native-role-contract';
import { sameSlot, validPlayerId, validSolution } from './native-squad-contract';

export type ScoutIdentity = Pick<PlayerExport,'id'|'name'|'position'|'club'|'age'>;
export type NativeScoutPlayer = ScoutIdentity & {readonly clubUid:number | null};
export type ScoutRequest =
  | {kind:'shortlist';ids:readonly string[]}
  | {kind:'roles';ids:readonly string[];roleId:string;referenceId:string|null}
  | {kind:'contribution';playerId:string;clubUid:number|null;formation:FormationId}
  | {kind:'club';ids:readonly string[];clubUid:number;formation:FormationId;slotId:string;candidateId:string|null};
export interface ScoutSummary {player:NativeScoutPlayer;bestRole:{id:string;score:number;coverage:number}|null}
export interface ScoutRoleRow {player:NativeScoutPlayer;result:ScoredRole}
export interface ScoutResults {
  shortlist:{rows:ScoutSummary[]};roles:{rows:ScoutRoleRow[];reference:ScoutRoleRow|null};
  contribution:SquadContributionAssessment;club:{scenario:ScoutClubScenario|null;slotNeed:ScoutSlotNeed};
}
const fail=()=>{throw new Error('Malformed native scouting response');};
function same(a:unknown,b:unknown):boolean {
  if(a===b)return true;
  if(Array.isArray(a)&&Array.isArray(b))return a.length===b.length&&a.every((item,i)=>same(item,b[i]));
  return record(a)&&record(b)&&exactKeys(a,Object.keys(b))&&Object.keys(b).every(k=>same(a[k],b[k]));
}
function validPlayer(value:unknown,selected:NativeSourceSelection):value is NativeScoutPlayer {
  return record(value)&&exactKeys(value,['id','name','position','club','clubUid','age'])&&validPlayerId(value.id,selected)&&
    text(value.name,1024)&&text(value.position,128)&&(value.clubUid===null||signedId(value.clubUid))&&
    (value.club===null||(value.clubUid!==null&&text(value.club,1024)))&&(value.age===null||integer(value.age,0,200));
}
function diffMatches(value:Record<string,unknown>,before:SquadSolution|null,after:SquadSolution|null,key='roleFitDelta'){
  return before?.complete&&after?.complete ? value[key]===Math.round((after.averageRoleScore!-before.averageRoleScore!)*10)/10&&
    value.changedSlots===after.lineup.filter((item,i)=>before.lineup[i]?.playerId!==item.playerId).length :
    value[key]===null&&value.changedSlots===null;
}
function assignment(solution:SquadSolution|null,id:string|null){return solution?.lineup.find(item=>item.playerId===id)??null;}
export function parseNativeScout<K extends ScoutRequest['kind']>(
  value:unknown,selected:NativeSourceSelection,request:Extract<ScoutRequest,{kind:K}>
):ScoutResults[K];
export function parseNativeScout(value:unknown,selected:NativeSourceSelection,request:ScoutRequest):ScoutResults[ScoutRequest['kind']] {
  if(!record(value)||!exactKeys(value,['id','mode','request','data'])||value.id!==selected.id||value.mode!==selected.context.mode||
    !same(value.request,request)||!record(value.data))return fail();
  const data=value.data;
  const total=selected.source.database.counts.players;
  const ids='ids' in request?request.ids:[];
  if(ids.length>50||new Set(ids).size!==ids.length||!ids.every(id=>validPlayerId(id,selected)))return fail();
  const checkRows=(rows:unknown,validate:(row:Record<string,unknown>)=>boolean)=>{
    if(!Array.isArray(rows)||rows.length!==ids.length)return false;
    const seen=new Set<string>();
    return rows.every(row=>{
      if(!record(row)||!validPlayer(row.player,selected)||!ids.includes(row.player.id)||seen.has(row.player.id)||!validate(row))return false;
      seen.add(row.player.id);return true;
    });
  };
  if(request.kind==='shortlist'){
    if(!exactKeys(data,['rows'])||!checkRows(data.rows,row=>exactKeys(row,['player','bestRole'])&&
      (row.bestRole===null||(record(row.bestRole)&&exactKeys(row.bestRole,['id','score','coverage'])&&
      ROLE_PROFILES.some(role=>role.id===(row.bestRole as Record<string,unknown>).id)&&integer(row.bestRole.score,0,100)&&
      typeof row.bestRole.coverage==='number'&&row.bestRole.coverage>=.65&&row.bestRole.coverage<=1)))||
      !(data.rows as ScoutSummary[]).every((row,i)=>row.player.id===ids[i]))return fail();
  }else if(request.kind==='roles'){
    const role=ROLE_PROFILES.find(item=>item.id===request.roleId);
    if(!role)return fail();
    const validRow=(row:Record<string,unknown>)=>exactKeys(row,['player','result'])&&validRole(row.result,role);
    if(!exactKeys(data,['rows','reference'])||!checkRows(data.rows,validRow)||
      (request.referenceId===null?data.reference!==null:!record(data.reference)||!validPlayer(data.reference.player,selected)||
      data.reference.player.id!==request.referenceId||!validRow(data.reference)))return fail();
    const rows=data.rows as ScoutRoleRow[];
    if(!rows.every((row,i)=>{
      if(!i)return true;const prev=rows[i-1]!;
      return ((prev.result.score??-1)-(row.result.score??-1)||prev.result.coverage-row.result.coverage||
        ids.indexOf(row.player.id)-ids.indexOf(prev.player.id))>=0;
    }))return fail();
  }else{
    const formation=request.formation;
    const solution=(v:unknown,max:number,excluded:string[]=[]):v is SquadSolution=>
      validSolution(v,selected,{formation,lockedSlots:{},excludedPlayerIds:excluded},max);
    if(request.kind==='contribution'){
      if(!exactKeys(data,['status','formation','baseline','withoutPlayer','assignment','roleFitDelta','changedSlots'])||
        data.formation!==formation||!validPlayerId(request.playerId,selected))return fail();
      if(data.baseline===null){
        if(data.status!=='player-not-found'||data.withoutPlayer!==null||data.assignment!==null||!diffMatches(data,null,null))return fail();
      }else{
        if(!solution(data.baseline,total)||!solution(data.withoutPlayer,total,[request.playerId]))return fail();
        const row=assignment(data.baseline,request.playerId);
        const status=!data.baseline.complete?'insufficient-data':!row?'not-selected':!data.withoutPlayer.complete?'required-for-complete-xi':'comparison-ready';
        if(data.status!==status||!same(data.assignment,row)||!diffMatches(data,status==='comparison-ready'?data.withoutPlayer:null,data.baseline))return fail();
      }
    }else{
      if(!exactKeys(data,['scenario','slotNeed'])||!record(data.slotNeed))return fail();
      const need=data.slotNeed;
      const slot=FORMATIONS[formation].find(item=>item.id===request.slotId);
      if(!slot||!exactKeys(need,['slot','clubPlayerCount','baseline','incumbent','internalDepth','candidateDepthTrial','candidates'])||
        !sameSlot(need.slot,slot)||!integer(need.clubPlayerCount,0,total))return fail();
      const count=need.clubPlayerCount;
      if(count===0?need.baseline!==null:!solution(need.baseline,count))return fail();
      const baseline=need.baseline as SquadSolution|null;
      const incumbent=baseline?.lineup.find(item=>item.slot.id===slot.id)??null;
      if(!same(need.incumbent,incumbent))return fail();
      const depth=need.internalDepth;
      if(incumbent?!record(depth)||!exactKeys(depth,['withoutIncumbent','replacement','averageRoleFitDelta','changedSlots'])||
        !solution(depth.withoutIncumbent,count,[incumbent.playerId])||
        !same(depth.replacement,depth.withoutIncumbent.lineup.find(item=>item.slot.id===slot.id)??null)||
        !diffMatches(depth,baseline,depth.withoutIncumbent,'averageRoleFitDelta'):depth!==null)return fail();
      if(!Array.isArray(need.candidates)||need.candidates.length!==ids.length)return fail();
      const seen=new Set<string>();
      const role=ROLE_PROFILES.find(item=>item.id===slot.roleId)!;
      for(const row of need.candidates){
        if(!record(row)||!exactKeys(row,['candidateId','name','club','position','status','roleFit','coverage','differenceFromIncumbent','evidence','missing'])||
          !validPlayerId(row.candidateId,selected)||!ids.includes(row.candidateId)||seen.has(row.candidateId)||
          !text(row.name,1024)||!text(row.position,128)||(row.club!==null&&!text(row.club,1024)))return fail();
        seen.add(row.candidateId);
        if(row.status==='eligible'||row.status==='insufficient-attributes'){
          if(!validRole({id:role.id,title:role.title,slot:role.slot,score:row.roleFit,coverage:row.coverage,evidence:row.evidence,missing:row.missing},role)||
            (row.status==='eligible')!==(row.roleFit!==null)||count===0||
            row.differenceFromIncumbent!==(row.roleFit!==null&&incumbent?(row.roleFit as number)-incumbent.roleScore:null))return fail();
        }else if(!['club-not-found','candidate-club-unknown','already-in-club','position-ineligible'].includes(String(row.status))||
          (count===0)!==(row.status==='club-not-found')||row.roleFit!==null||row.coverage!==null||row.differenceFromIncumbent!==null||
          !same(row.evidence,[])||!same(row.missing,[]))return fail();
      }
      const candidates=need.candidates as ScoutSlotNeed['candidates'];
      if(!candidates.every((row,i)=>!i||(candidates[i-1]!.roleFit??-1)>=(row.roleFit??-1)))return fail();
      const candidate=candidates.find(row=>row.candidateId===request.candidateId);
      if(request.candidateId!==null&&!candidate)return fail();
      const trial=need.candidateDepthTrial;
      if(candidate?.status==='eligible'&&incumbent){
        if(!record(trial)||!exactKeys(trial,['candidateId','withCandidate','candidateAssignment','averageRoleFitDelta','changedSlots'])||
          trial.candidateId!==request.candidateId||!solution(trial.withCandidate,count+1,[incumbent.playerId])||
          !same(trial.candidateAssignment,assignment(trial.withCandidate,request.candidateId))||
          !diffMatches(trial,(depth as NonNullable<ScoutSlotNeed['internalDepth']>).withoutIncumbent,trial.withCandidate,'averageRoleFitDelta'))return fail();
      }else if(trial!==null)return fail();
      const scenario=data.scenario;
      if(!candidate){if(scenario!==null)return fail();}
      else{
        if(!record(scenario)||!exactKeys(scenario,['status','clubPlayerCount','before','after','candidateAssignment','previousAssignment','roleFitDelta','changedSlots'])||
          scenario.clubPlayerCount!==count)return fail();
        if(['club-not-found','candidate-club-unknown','already-in-club'].includes(candidate.status)){
          if(scenario.status!==candidate.status||scenario.before!==null||scenario.after!==null||scenario.candidateAssignment!==null||
            scenario.previousAssignment!==null||!diffMatches(scenario,null,null))return fail();
        }else{
          if(!same(scenario.before,baseline)||!solution(scenario.after,count+1)||!baseline)return fail();
          const a=assignment(scenario.after,request.candidateId);
          const status=!scenario.after.complete?'incomplete-xi':!baseline.complete?'fills-xi-gap':a?'changes-xi':'not-selected';
          if(scenario.status!==status||!same(scenario.candidateAssignment,a)||
            !same(scenario.previousAssignment,baseline.lineup.find(item=>item.slot.id===a?.slot.id)??null)||
            !diffMatches(scenario,baseline,scenario.after))return fail();
        }
      }
    }
  }
  return data as unknown as ScoutResults[ScoutRequest['kind']];
}
