import { ROLE_PROFILES } from '@managerhub/domain/football-role-registry';
import type { buildTrainingFocus } from '@managerhub/domain/training-focus';
import type { SquadSolution } from '@managerhub/domain/squad-optimizer';
import { exactKeys, integer, record, sameJson } from './native-contract';

type TrainingFocus = NonNullable<ReturnType<typeof buildTrainingFocus>>;
const roles = new Map(ROLE_PROFILES.map(role => [role.id, role]));
const order = (a: {key:string;priority:number}, b: {key:string;priority:number}) =>
  b.priority-a.priority||(a.key<b.key?-1:a.key>b.key?1:0);

/** Validate the compact result against the already validated authoritative XI, role
 * demands, exact native player IDs and all visible aggregate consistency rules. */
export function validTrainingFocus(value:unknown,baseline:SquadSolution,benchmark:number):value is TrainingFocus {
  if(!integer(benchmark,1,20)||!record(value)||!exactKeys(value,['benchmark','rows','team'])||
    value.benchmark!==benchmark||!Array.isArray(value.rows)||value.rows.length!==11||!Array.isArray(value.team))return false;
  const totals=new Map<string,{total:number;priority:number;affected:number}>();
  let missing=0;
  for(const [i,row] of value.rows.entries()){
    const assignment=baseline.lineup[i]!,role=roles.get(assignment.slot.roleId);
    if(!role||!record(row)||!exactKeys(row,['assignment','nativeId','roleTitle','missing','priorities'])||
      !sameJson(row.assignment,assignment)||row.nativeId!==Number(assignment.playerId.slice(13))||row.roleTitle!==role.title||
      !integer(row.missing,0,Object.keys(role.demands).length)||!Array.isArray(row.priorities)||
      row.priorities.length+row.missing>Object.keys(role.demands).length)return false;
    missing+=row.missing;
    const demands=new Map(Object.entries(role.demands));
    for(const key of demands.keys()){
      const total=totals.get(key)||{total:0,priority:0,affected:0};
      total.total++;totals.set(key,total);
    }
    const seen=new Set<string>();
    for(const [j,entry] of row.priorities.entries()){
      if(!record(entry)||!exactKeys(entry,['key','priority','value'])||typeof entry.key!=='string'||seen.has(entry.key)||
        !demands.has(entry.key)||!integer(entry.value,1,benchmark-1)||
        entry.priority!==(benchmark-entry.value)*demands.get(entry.key)!||
        (j>0&&order(row.priorities[j-1],entry as {key:string;priority:number})>=0))return false;
      seen.add(entry.key);
      const total=totals.get(entry.key)!;total.priority+=entry.priority as number;total.affected++;
    }
  }
  if(value.team.length!==totals.size)return false;
  const seen=new Set<string>();let teamMissing=0;
  for(const [i,entry] of value.team.entries()){
    if(!record(entry)||!exactKeys(entry,['key','priority','affected','observed','missing'])||
      typeof entry.key!=='string'||seen.has(entry.key))return false;
    const total=totals.get(entry.key);
    if(!total||entry.priority!==total.priority||entry.affected!==total.affected||
      !integer(entry.observed,total.affected,total.total)||entry.missing!==total.total-entry.observed||
      (i>0&&order(value.team[i-1],entry as {key:string;priority:number})>=0))return false;
    seen.add(entry.key);teamMissing+=entry.missing as number;
  }
  return missing===teamMissing;
}
