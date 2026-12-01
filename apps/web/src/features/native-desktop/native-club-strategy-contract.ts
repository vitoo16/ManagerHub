import { compareYouthOrder, type buildYouthPipeline } from '@managerhub/domain/club-planning';
import { CONTINUITY_YEARS, type buildClubContinuity, type ContinuityCriteria } from '@managerhub/domain/club-continuity';
import { calendarAnniversary, calendarDateStamp } from '@managerhub/domain/fm2013-calendar-age';
import { FORMATIONS, declaredPositions, type FormationId, type SquadSolution } from '@managerhub/domain/squad-optimizer';
import { compareSquadScenarios, type SquadPlanConfig } from '@managerhub/domain/squad-scenarios';
import { ROLE_PROFILES } from '@managerhub/domain/football-role-registry';
import { exactKeys, integer, record, signedId, text, type NativeSourceSelection } from './native-contract';
import { sameSlot, validAssignment, validPlayerId, validSolution } from './native-squad-contract';

export const YOUTH_PAGE_SIZE=10;
export type YouthRequest={kind:'youth';formation:FormationId;maxAge:number;offset:number};
export type ContinuityRequest={kind:'continuity';plan:SquadPlanConfig;criteria:ContinuityCriteria};
export type NativeYouthReport=NonNullable<ReturnType<typeof buildYouthPipeline>>&{total:number};
export type NativeContinuityReport=ReturnType<typeof buildClubContinuity>;

const fail=()=>{throw new Error('Malformed native club strategy response');};
const validDate=(v:unknown)=>v===null||(typeof v==='string'&&calendarDateStamp(v)!==null);
const money=(v:unknown)=>v===null||integer(v,0,0x7fffffff);
const age=(v:unknown)=>v===null||integer(v,0,1998);
function same(a:unknown,b:unknown):boolean {
  if(a===b)return true;
  if(Array.isArray(a)&&Array.isArray(b))return a.length===b.length&&a.every((v,i)=>same(v,b[i]));
  return record(a)&&record(b)&&exactKeys(a,Object.keys(b))&&Object.keys(b).every(k=>same(a[k],b[k]));
}

export function parseNativeYouth(data:unknown,selected:NativeSourceSelection,request:YouthRequest):NativeYouthReport {
  const size=selected.context.managedClub!.playerCount;
  if(!record(data)||!exactKeys(data,['rows','total','unknownAge'])||!integer(data.total,0,size)||
    !integer(data.unknownAge,0,size-data.total)||!integer(request.maxAge,16,23)||
    !integer(request.offset,0,Math.max(0,data.total-1))||request.offset%YOUTH_PAGE_SIZE!==0||
    !Array.isArray(data.rows)||data.rows.length!==Math.min(YOUTH_PAGE_SIZE,data.total-request.offset))return fail();
  const seen=new Set<string>();
  const rows:NativeYouthReport['rows']=[];
  const slots=FORMATIONS[request.formation];
  for(const row of data.rows){
    if(!record(row)||!exactKeys(row,['id','uid','name','age','position','best','incumbent','fitGap','startsInModel','contractExpiry','wage'])||
      !signedId(row.uid)||!validPlayerId(row.id,selected)||row.id!==selected.source.sha256.slice(0,12)+':'+row.uid||seen.has(row.id)||
      !text(row.name,1024)||!text(row.position,128)||!integer(row.age,0,request.maxAge)||!validDate(row.contractExpiry)||
      !money(row.wage)||typeof row.startsInModel!=='boolean'||(row.incumbent!==null&&!text(row.incumbent,1024)))return fail();
    const best=row.best;
    if(best!==null){
      if(!record(best)||!exactKeys(best,['slot','roleTitle','score','coverage'])||
        !integer(best.score,0,100)||typeof best.coverage!=='number'||best.coverage<.65||best.coverage>1||
        !Number.isFinite(best.coverage))return fail();
      const slot=slots.find(s=>sameSlot(best.slot,s));
      if(!slot||!declaredPositions(row.position).has(slot.position)||
        ROLE_PROFILES.find(role=>role.id===slot.roleId)?.title!==best.roleTitle)return fail();
    }
    if((best===null||row.incumbent===null)?row.fitGap!==null:!integer(row.fitGap,-100,100))return fail();
    if(best===null&&(row.incumbent!==null||row.startsInModel))return fail();
    const parsed=row as unknown as NativeYouthReport['rows'][number];
    if(rows.length&&compareYouthOrder(rows.at(-1)!,parsed)>0)return fail();
    seen.add(row.id);rows.push(parsed);
  }
  return {rows,total:data.total,unknownAge:data.unknownAge};
}

const ISSUE_ORDER=['loaned-in','contract-unknown','contract-ending','age-unknown','age-limit','wage-unknown','wage-limit','excluded'];
function validWages(value:unknown,complete:boolean){
  if(!record(value)||!exactKeys(value,['known','missing','total']))return false;
  if(!complete)return value.known===null&&value.missing===null&&value.total===null;
  return integer(value.known,0,11*0x7fffffff)&&integer(value.missing,0,11)&&
    value.total===(value.missing===0?value.known:null);
}
export function parseNativeContinuity(data:unknown,selected:NativeSourceSelection,request:ContinuityRequest):NativeContinuityReport {
  const {plan,criteria}=request,total=selected.context.managedClub!.playerCount;
  if(!CONTINUITY_YEARS.includes(criteria.years)||!integer(criteria.maxAge,18,45)||
    !integer(criteria.minimumAverageFit,0,100)||(criteria.maximumWeeklyWageGbp!==null&&!integer(criteria.maximumWeeklyWageGbp,0,10_000_000)))return fail();
  const actualDate=selected.source.summary?.gameDate??selected.source.database.headerGameDate;
  const horizon=actualDate?calendarAnniversary(actualDate,criteria.years):null;
  if(data===null)return null;
  if(!record(data)||!exactKeys(data,['horizon','rows','future','currentWages','futureWages','rosterCount','retainedCount','atRisk','releasedPins','fitGoalMet','comparison'])||
    !horizon||data.horizon!==horizon||data.rosterCount!==total||!integer(data.retainedCount,0,total)||
    !integer(data.atRisk,0,11)||!Array.isArray(data.rows)||data.rows.length!==11||
    !Array.isArray(data.releasedPins)||new Set(data.releasedPins).size!==data.releasedPins.length||
    !data.releasedPins.every(id=>typeof id==='string'&&Object.hasOwn(plan.lockedSlots,id)))return fail();
  const futurePlan={formation:plan.formation,lockedSlots:Object.fromEntries(Object.entries(plan.lockedSlots).filter(([id])=>!(data.releasedPins as string[]).includes(id))),
    excludedPlayerIds:plan.excludedPlayerIds};
  if(!validSolution(data.future,selected,futurePlan,data.retainedCount)||
    !validWages(data.currentWages,true)||!validWages(data.futureWages,data.future.complete)||
    data.fitGoalMet!==(data.future.complete?data.future.averageRoleScore!>=criteria.minimumAverageFit:null))return fail();
  const slots=FORMATIONS[plan.formation],ids=new Set<string>(),lineup:SquadSolution['lineup'][number][]=[];
  const riskSlots:string[]=[];
  for(const [i,row] of data.rows.entries()){
    const slot=slots[i]!;
    if(!record(row)||!exactKeys(row,['assignment','ageAtHorizon','expiry','issues','replacement','replacementAge'])||
      !validAssignment(row.assignment,selected,slot)||ids.has(row.assignment.playerId)||
      plan.excludedPlayerIds.includes(row.assignment.playerId)||
      (plan.lockedSlots[slot.id]!==undefined&&plan.lockedSlots[slot.id]!==row.assignment.playerId)||
      !age(row.ageAtHorizon)||!validDate(row.expiry)||!Array.isArray(row.issues)||
      !row.issues.every((issue,j)=>typeof issue==='string'&&issue!=='excluded'&&ISSUE_ORDER.includes(issue)&&
        (j===0||ISSUE_ORDER.indexOf((row.issues as string[])[j-1]!)<ISSUE_ORDER.indexOf(issue))))return fail();
    const issues=row.issues;
    if(issues.includes('contract-unknown')!==(row.expiry===null)||
      issues.includes('contract-ending')!==(typeof row.expiry==='string'&&row.expiry<=horizon)||
      issues.includes('age-unknown')!==(row.ageAtHorizon===null)||
      issues.includes('age-limit')!==(typeof row.ageAtHorizon==='number'&&row.ageAtHorizon>criteria.maxAge)||
      (criteria.maximumWeeklyWageGbp===null&&(issues.includes('wage-limit')||issues.includes('wage-unknown')))||
      (issues.includes('wage-unknown')&&issues.includes('wage-limit')))return fail();
    const replacement=data.future.lineup[i]??null;
    if(!same(row.replacement,replacement)||
      (replacement===null?row.replacementAge!==null:!integer(row.replacementAge,0,criteria.maxAge)))return fail();
    if(issues.length)riskSlots.push(slot.id);
    ids.add(row.assignment.playerId);lineup.push(row.assignment);
  }
  if(data.atRisk!==riskSlots.length||
    !same([...data.releasedPins].sort(),Object.keys(plan.lockedSlots).filter(id=>riskSlots.includes(id)).sort())||
    !Object.keys(plan.lockedSlots).every(id=>slots.some(slot=>slot.id===id)))return fail();
  const averageRoleScore=Math.round(lineup.reduce((sum,row)=>sum+row.roleScore,0)/11*10)/10;
  const baseline:SquadSolution={formation:plan.formation,complete:true,lineup,diagnostics:[],averageRoleScore,reason:null,model:'role-fit-heuristic-v1'};
  if(!same(data.comparison,compareSquadScenarios(baseline,data.future)))return fail();
  return data as unknown as NonNullable<NativeContinuityReport>;
}
