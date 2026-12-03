import { ATTRIBUTE_GROUPS, ATTRIBUTE_LABELS, type AttributeKey, type PlayerExport } from './player-import';
import { ROLE_PROFILES, type RoleProfile } from './football-role-registry';
export { ROLE_PROFILES, type RoleProfile } from './football-role-registry';

export interface ScoredRole {
  readonly id: string;
  readonly title: string;
  readonly slot: string;
  readonly score: number | null;  // 0–100 derived index, NOT FM CA
  readonly coverage: number;
  readonly evidence: readonly { attribute: AttributeKey; value: number; weight: number }[];
  readonly missing: readonly AttributeKey[];
}
/**
 * Returns a role attribute-fit estimate, not native positional familiarity.
 * Score is suppressed when fewer than 65% weighted requirements are observed.
 */
export function scoreRole<T extends Pick<PlayerExport,'attributes'>>(player:T,role:RoleProfile):ScoredRole {
  const demands=Object.entries(role.demands) as [AttributeKey,number][];
  const total=demands.reduce((sum,[,w])=>sum+w,0);
  let seen=0,sum=0;
  const evidence:ScoredRole['evidence'][number][]=[];
  const missing:AttributeKey[]=[];
  for(const [attribute,weight] of demands){
    const value=player.attributes[attribute];
    if(value===undefined || !Number.isInteger(value) || value<1 || value>20){missing.push(attribute);continue;}
    evidence.push({attribute,value,weight});
    seen+=weight;sum+=((value-1)/19)*weight;
  }
  const coverage=total?seen/total:0;
  const score=coverage>=0.65 && seen>0 ? Math.round((sum/seen)*100):null;
  return {id:role.id,title:role.title,slot:role.slot,score,coverage,evidence,missing};
}
/** Attribute development priority relative to a manager's explicit target. */
export function roleDevelopmentPriority(value: number, benchmark: number, weight: number): number {
  return Math.max(0, benchmark - value) * weight;
}
export function analyzeRoles(player:PlayerExport):ScoredRole[] {
  return ROLE_PROFILES.map(profile=>scoreRole(player,profile))
    .sort((a,b)=>(b.score??-1)-(a.score??-1)||b.coverage-a.coverage);
}
export interface AttributeInsight { readonly key: AttributeKey; readonly label:string;readonly value:number;}
function observedAttribute(value:unknown): value is number {
  return typeof value==='number' && Number.isInteger(value) && value>=1 && value<=20;
}
export function getAttributeInsights(player:Pick<PlayerExport,'attributes'>): { strongest:AttributeInsight[]; weakest:AttributeInsight[] } {
  const observations=(Object.entries(player.attributes) as [AttributeKey,number][])
    .filter(([key,value])=>Object.hasOwn(ATTRIBUTE_LABELS,key)&&observedAttribute(value))
    .map(([key,value])=>({key,label:ATTRIBUTE_LABELS[key],value}));
  return {
    strongest:[...observations].sort((a,b)=>b.value-a.value).slice(0,4),
    weakest:[...observations].sort((a,b)=>a.value-b.value).slice(0,4)
  };
}
/**
 * Generic attributes-only summary, never eCA on the 1–200 scale.
 * No imputation or predicted PA.
 */
export function attributeStrengthIndex(player:Pick<PlayerExport,'attributes'>): { index:number|null; observed:number } {
  const values=Object.entries(player.attributes).filter(([key,value])=>Object.hasOwn(ATTRIBUTE_LABELS,key)&&observedAttribute(value)).map(([,value])=>value);
  return {index:values.length>=8?Math.round(values.reduce((a,b)=>a+(b-1)/19,0)/values.length*100):null,observed:values.length};
}
export interface AttributeGroupSummary{readonly name:string;readonly score:number|null;readonly observed:number;}
export function attributeGroupSummary(player:Pick<PlayerExport,'attributes'>):AttributeGroupSummary[] {
  return Object.entries(ATTRIBUTE_GROUPS).map(([name,keys])=>{
    const values=keys.map(key=>player.attributes[key]).filter(observedAttribute);
    return {name,score:values.length?Math.round(values.reduce((a,b)=>a+b,0)/values.length*10)/10:null,observed:values.length};
  });
}
