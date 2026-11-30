import './register-typescript.mjs';
import {writeFile} from 'node:fs/promises';
const {ATTRIBUTE_LABELS} = await import('../../packages/domain/src/player-import.ts');
const {getEditionRoles,getRoleDutyProfile} = await import('../../packages/domain/src/football-role-registry.ts');
const {developmentResult,developmentAllocation}=await import('./development-oracle.mjs');
const output=process.argv[2];
if(!output) throw Error('Pass temporary fixture path');
const keys=Object.keys(ATTRIBUTE_LABELS);
const targets=getEditionRoles('FM2013').flatMap(role=>role.positions.flatMap(position=>role.duties.filter(duty=>duty!=='automatic').map(duty=>({position,roleId:role.id,duty}))));
const cases=[];
for(const target of targets){
  const demands=Object.keys(getRoleDutyProfile('FM2013',target.roleId,target.position,target.duty).demands);
  for(const seed of [0,1,2,3]){
    const attributes=Object.fromEntries(keys.flatMap((key,i)=>seed===2&&i%3===0?[]:[[key,seed===3?20:seed===1?1+(i*7)%20:10]]));
    const player={attributes,positions:{[target.position]:seed===2?0:20},leftFoot:seed===2?null:20,rightFoot:7,actualCa:130,potentialAbility:seed===2?-8:160};
    const locked=demands.filter(key=>attributes[key]!==undefined).slice(0,1);
    const changed=demands.find(key=>!locked.includes(key)&&attributes[key]!==undefined&&attributes[key]<20);
    const scenario={target,benchmark:seed===3?20:16,locked,overrides:changed?{[changed]:attributes[changed]+1}:{}};
    const points=[1,5,40,40][seed];
    const mode=seed%2===0?'editor':'realism';
    const build=seed===3?null:'13.3.3f359652';
    cases.push({player,scenario,points,mode,build,result:developmentResult(player,build,scenario,mode),allocation:developmentAllocation(player,build,scenario,points)});
  }
}
await writeFile(output,JSON.stringify({cases}),{flag:'wx'});
