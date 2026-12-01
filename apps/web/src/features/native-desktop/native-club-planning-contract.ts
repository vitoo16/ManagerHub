import { PLANNING_HORIZONS, type buildClubContractRunway, type compareTransferLineup,
  type evaluateTransferAssumptions, type TransferAssumptions, type TransferDecision } from '@managerhub/domain/club-planning';
import type { FormationId } from '@managerhub/domain/squad-optimizer';
import type { DecodedSaveClub } from '@managerhub/domain/fm2013-offline';
import { exactKeys, integer, record, signedId, text, type NativeSourceSelection } from './native-contract';
import { validSolution } from './native-squad-contract';
import { parseNativeYouth, parseNativeContinuity, type YouthRequest, type ContinuityRequest,
  type NativeYouthReport, type NativeContinuityReport } from './native-club-strategy-contract';

export const CONTRACT_PAGE_SIZE = 15;
export const TRANSFER_SEARCH_LIMIT = 24;
export type ContractFinance = Pick<DecodedSaveClub, 'financeType'|'balanceGbp'|'transferBudgetGbp'|
  'transferBudgetSeasonGbp'|'weeklyWageBillGbp'|'weeklyWageBudgetGbp'>;

export type ClubPlanningRequest =
  | YouthRequest | ContinuityRequest
  | {kind:'runway';offset:number;weeks:number}
  | {kind:'search';decision:TransferDecision;query:string}
  | {kind:'transfer';uid:number;formation:FormationId;assumptions:TransferAssumptions};
export interface TransferCandidate {
  uid:number;displayName:string;clubUid:number|null;clubName:string|null;wage:number|null;isLoanedIn:boolean;
}
export interface ClubPlanningResults {
  youth: NativeYouthReport;
  continuity: NativeContinuityReport;
  runway: ReturnType<typeof buildClubContractRunway> & {finance:ContractFinance;total:number;flatWageCost:number|null};
  search: TransferCandidate[];
  transfer: {financial:NonNullable<ReturnType<typeof evaluateTransferAssumptions>>;lineup:NonNullable<ReturnType<typeof compareTransferLineup>>};
}

const fail=()=>{throw new Error('Malformed native club planning response');};
const maybeInteger=(v:unknown,min=-Number.MAX_SAFE_INTEGER,max=Number.MAX_SAFE_INTEGER)=>
  v===null||integer(v,min,max);
function same(a:unknown,b:unknown):boolean {
  return a===b||(Array.isArray(a)&&Array.isArray(b)?a.length===b.length&&a.every((item,i)=>same(item,b[i])):record(a)&&record(b)&&exactKeys(a,Object.keys(b))&&Object.keys(b).every(k=>same(a[k],b[k])));
}
const financeKeys=['balanceGbp','transferBudgetGbp','transferBudgetSeasonGbp','weeklyWageBillGbp','weeklyWageBudgetGbp'] as const;
function validFinance(v:unknown):v is ContractFinance {
  return record(v)&&exactKeys(v,['financeType',...financeKeys])&&
    ['none','basic','full'].some(t=>v.financeType===t)&&financeKeys.every(k=>maybeInteger(v[k],-0x80000000,0x7fffffff))&&
    (v.financeType==='full'||financeKeys.slice(1).every(k=>v[k]===null))&&
    (v.financeType!=='none'||v.balanceGbp===null);
}
function eligible(decision:TransferDecision,belongs:boolean,loaned:boolean){
  return decision==='buy'?!belongs&&!loaned:belongs&&(decision==='keep'||!loaned);
}
const date=(v:unknown)=>v===null||(typeof v==='string'&&/^\d{4}-\d{2}-\d{2}$/u.test(v));
const nullableMoneyKeys=['fee','cashMovement','wageBefore','wageAfter','wageDelta','projectedWageBill',
  'remainingWageBudget','remainingTransferBudget','immediateCash','incrementalCash'] as const;

export function parseNativeClubPlanning<K extends ClubPlanningRequest['kind']>(
  value:unknown,selected:NativeSourceSelection,request:Extract<ClubPlanningRequest,{kind:K}>
):ClubPlanningResults[K];
export function parseNativeClubPlanning(value:unknown,selected:NativeSourceSelection,request:ClubPlanningRequest):ClubPlanningResults[ClubPlanningRequest['kind']]{
  const club=selected.context.managedClub;
  if(!club||!record(value)||!exactKeys(value,['id','mode','clubUid','request','data'])||value.id!==selected.id||
    value.mode!==selected.context.mode||value.clubUid!==club.uid||!same(value.request,request))return fail();
  const data=value.data,total=club.playerCount;
  if(request.kind==='youth')return parseNativeYouth(data,selected,request);
  if(request.kind==='continuity')return parseNativeContinuity(data,selected,request);
  if(request.kind==='runway'){
    if(!record(data)||!exactKeys(data,['finance','total','rows','knownWage','missingWage','missingExpiry','totalPlayerWage',
      'expiringWithinYear','expired','flatWageCost'])||!validFinance(data.finance)||data.total!==total||
      !integer(request.offset,0,Math.max(0,total-1))||request.offset%CONTRACT_PAGE_SIZE!==0||
      !PLANNING_HORIZONS.some(n=>n===request.weeks)||!Array.isArray(data.rows)||
      data.rows.length!==Math.min(CONTRACT_PAGE_SIZE,total-request.offset)||
      !integer(data.knownWage,0,0x7fffffff*total)||!integer(data.missingWage,0,total)||!integer(data.missingExpiry,0,total)||
      !integer(data.expiringWithinYear,0,total-data.missingExpiry)||!integer(data.expired,0,total-data.missingExpiry-data.expiringWithinYear)||
      data.totalPlayerWage!==(data.missingWage===0&&total>0?data.knownWage:null)||
      data.flatWageCost!==(data.finance.weeklyWageBillGbp===null?null:data.finance.weeklyWageBillGbp*request.weeks))return fail();
    const seen=new Set<number>();
    let priorDays=-Infinity,priorUid=-Infinity;
    for(const row of data.rows){
      if(!record(row)||!exactKeys(row,['uid','name','age','position','wage','expiry','daysRemaining','loanedIn'])||
        !signedId(row.uid)||seen.has(row.uid)||!text(row.name,1024)||!text(row.position,128)||!maybeInteger(row.age,0,1998)||
        !maybeInteger(row.wage,0,0x7fffffff)||!date(row.expiry)||!maybeInteger(row.daysRemaining,-730000,730000)||
        (row.expiry===null&&row.daysRemaining!==null)||typeof row.loanedIn!=='boolean')return fail();
      const days=(row.daysRemaining as number|null)??Infinity;
      if(days<priorDays||(days===priorDays&&row.uid<=priorUid))return fail();
      priorDays=days;priorUid=row.uid;seen.add(row.uid);
    }
    return data as unknown as ClubPlanningResults['runway'];
  }
  if(request.kind==='search'){
    if(!Array.isArray(data)||data.length>TRANSFER_SEARCH_LIMIT)return fail();
    const needle=request.query.trim().toLowerCase(),seen=new Set<number>();
    for(const row of data){
      if(!record(row)||!exactKeys(row,['uid','displayName','clubUid','clubName','wage','isLoanedIn'])||
        !signedId(row.uid)||seen.has(row.uid)||!text(row.displayName,1024)||
        (row.clubUid!==null&&!signedId(row.clubUid))||(row.clubName!==null&&(row.clubUid===null||!text(row.clubName,1024)))||
        !maybeInteger(row.wage,0,0x7fffffff)||typeof row.isLoanedIn!=='boolean'||
        !eligible(request.decision,row.clubUid===club.uid,row.isLoanedIn)||
        (!row.displayName.toLowerCase().includes(needle)&&String(row.uid)!==needle))return fail();
      seen.add(row.uid);
    }
    return data as TransferCandidate[];
  }
  if(!record(data)||!exactKeys(data,['financial','lineup'])||!record(data.financial)||!record(data.lineup))return fail();
  const {financial,lineup}=data, {decision,weeks}=request.assumptions;
  const afterTotal=total+(decision==='buy'?1:decision==='sell'||decision==='loan'?-1:0);
  const playerId=selected.source.sha256.slice(0,12)+':'+request.uid;
  const plan={formation:request.formation,lockedSlots:{},excludedPlayerIds:[] as string[]};
  if(!exactKeys(financial,['decision','weeks','status',...nullableMoneyKeys])||financial.decision!==decision||financial.weeks!==weeks||
    !nullableMoneyKeys.every(k=>maybeInteger(financial[k]))||
    !['fee','wageBefore','wageAfter','projectedWageBill'].every(k=>maybeInteger(financial[k],0))||
    (decision==='buy'&&financial.wageBefore!==0)||(decision==='sell'&&financial.wageAfter!==0)||
    (decision==='keep'&&(financial.fee!==0||financial.wageDelta!==0||financial.wageBefore!==financial.wageAfter))||
    (decision!=='keep'&&financial.fee!==request.assumptions.feeGbp)||
    (decision!=='keep'&&decision!=='sell'&&financial.wageAfter!==request.assumptions.weeklyClubWageGbp)||
    !['within','exceeds','insufficient'].some(s=>financial.status===s)||
    !exactKeys(lineup,['before','after','rosterBefore','rosterAfter','fitDelta'])||lineup.rosterBefore!==total||lineup.rosterAfter!==afterTotal||
    !validSolution(lineup.before,selected,{...plan,excludedPlayerIds:decision==='buy'?[playerId]:[]},total)||
    !validSolution(lineup.after,selected,{...plan,excludedPlayerIds:decision==='sell'||decision==='loan'?[playerId]:[]},afterTotal)||
    ((decision==='keep'||decision==='renew')&&JSON.stringify(lineup.before)!==JSON.stringify(lineup.after))||
    lineup.fitDelta!==(lineup.before.complete&&lineup.after.complete?Math.round((lineup.after.averageRoleScore!-lineup.before.averageRoleScore!)*10)/10:null))return fail();
  return data as unknown as ClubPlanningResults['transfer'];
}
