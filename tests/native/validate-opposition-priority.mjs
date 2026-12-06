import './register-typescript.mjs';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { createHash } from 'node:crypto';

const {parseFm2013Container,extractFm2013Member}=await import('../../packages/domain/src/fm2013-offline/afe-container.ts');
const {parseFm2013GameDb}=await import('../../packages/domain/src/fm2013-offline/game-db-parser.ts');
const {FORMATIONS,declaredPositions}=await import('../../packages/domain/src/squad-optimizer.ts');
const {ROLE_PROFILES,scoreRole}=await import('../../packages/domain/src/player-analysis.ts');
const cases=JSON.parse(await readFile(process.argv[2],'utf8'));
const bytes=new Uint8Array(await readFile(process.argv[3]));
const container=await parseFm2013Container(bytes);
const db=parseFm2013GameDb(await extractFm2013Member(bytes,container,'game_db.dat'));
const prefix=createHash('sha256').update(bytes).digest('hex').slice(0,12)+':';
const roster=db.players.map(p=>({id:prefix+p.uid,name:p.displayName,position:p.positionSummary,attributes:p.attributes,clubUid:p.clubUid}));
const normalize = value => JSON.parse(JSON.stringify(value, (key, v) =>
  key === 'coverage' && typeof v === 'number' ? Math.round(v * 1e12) / 1e12 : v));
const known=v=>Number.isInteger(v)&&v>=1&&v<=20;
const mean=values=>values.every(known)?values.reduce((a,b)=>a+b,0)/values.length:null;
let complete=0;
for(const {request,response,selection,expected} of cases){
  assert.equal(response.id,selection.id);
  assert.equal(response.mode,'realism');
  assert.equal(response.clubUid,selection.context.managedClub.uid);
  assert.deepEqual(response.request,request);
  const {baseline,priority,maxBonus,model,trial}=response.data;
  assert.deepEqual(normalize(baseline),normalize(expected));
  assert.deepEqual(priority,request.priority);
  assert.equal(maxBonus,20);
  assert.equal(model,'hypothetical-lane-priority-v1');
  const lane=expected.lanes?.find(r=>r.lane===priority.lane);
  const attribute=lane?.attributes.find(a=>a.key===priority.attribute);
  if(!attribute||attribute.difference===null){
    assert.equal(trial,null);
    continue;
  }
  complete++;
  const {plan}=request;
  const slots=FORMATIONS[plan.formation];
  const own=roster.filter(p=>p.clubUid===response.clubUid);
  const pins=new Map(Object.entries(plan.lockedSlots).map(([slot,id])=>[id,slot]));
  // Independent exhaustive search, not a second Hungarian implementation.
  // Use the browser's decoded attributes and canonical TypeScript role scoring.
  const eligible=slots.map(slot=>own.filter(p=>!plan.excludedPlayerIds.includes(p.id)
    &&(!plan.lockedSlots[slot.id]||plan.lockedSlots[slot.id]===p.id)
    &&(!pins.has(p.id)||pins.get(p.id)===slot.id)
    &&declaredPositions(p.position).has(slot.position)).flatMap(p=>{
    const role=scoreRole(p,ROLE_PROFILES.find(r=>r.id===slot.roleId));
    const targeted=lane.ownSlots.includes(slot.id);
    const v=p.attributes[priority.attribute];
    if(role.score===null||(targeted&&!known(v)))return [];
    return [{id:p.id,score:role.score,coverage:role.coverage,objective:19*role.score+(targeted?20*(v-1):0)}];
  }));
  const used=new Set();
  function best(i,sum){
    if(i===slots.length)return sum;
    let max=-Infinity;
    for(const row of eligible[i]){
      if(used.has(row.id))continue;
      used.add(row.id);
      max=Math.max(max,best(i+1,sum+row.objective));
      used.delete(row.id);
    }
    return max;
  }
  assert.ok(trial.alternative.complete);
  assert.equal(trial.alternative.formation,plan.formation);
  assert.equal(trial.alternative.lineup.length,11);
  let objective=0;
  for(const [i,a] of trial.alternative.lineup.entries()){
    assert.deepEqual(a.slot,slots[i]);
    assert.ok(!used.has(a.playerId));
    used.add(a.playerId);
    const row=eligible[i].find(p=>p.id===a.playerId);
    assert.ok(row);
    assert.equal(a.roleScore,row.score);
    assert.ok(Math.abs(a.coverage-row.coverage)<1e-12);
    objective+=row.objective;
  }
  used.clear();
  assert.equal(objective,best(0,0));
  assert.equal(trial.alternative.averageRoleScore,Math.round(trial.alternative.lineup.reduce((s,a)=>s+a.roleScore,0)/11*10)/10);
  const changed=trial.alternative.lineup.filter(a=>!expected.own.lineup.some(b=>b.slot.id===a.slot.id&&b.playerId===a.playerId)).length;
  assert.equal(trial.comparison.changedSlots,changed);
  assert.equal(trial.comparison.changedPlayers,trial.alternative.lineup.filter(a=>!expected.own.lineup.some(b=>b.playerId===a.playerId)).length);
  assert.equal(trial.comparison.roleFitDelta,Math.round((trial.alternative.averageRoleScore-expected.own.averageRoleScore)*10)/10);
  assert.equal(trial.lane.lane,lane.lane);
  assert.deepEqual(trial.lane.ownSlots,lane.ownSlots);
  assert.deepEqual(trial.lane.opponentSlots,lane.opponentSlots);
  for(const a of trial.lane.attributes){
    const original=lane.attributes.find(b=>b.key===a.key);
    assert.deepEqual(a.opponent,original.opponent);
    assert.equal(a.opponentMean,original.opponentMean);
    const values=lane.ownSlots.map(slot=>{
      const id=trial.alternative.lineup.find(p=>p.slot.id===slot).playerId;
      const v=own.find(p=>p.id===id).attributes[a.key];
      return known(v)?v:null;
    });
    assert.deepEqual(a.own,values);
    assert.equal(a.ownMean,mean(values));
    assert.equal(a.difference,a.ownMean===null||a.opponentMean===null?null:a.ownMean-a.opponentMean);
    if(a.key===priority.attribute)assert.ok(a.ownMean>=original.ownMean);
  }
}
assert.equal(cases.length,336);
assert.equal(complete,112);
console.log(`${cases.length} priority requests on independent decoded rosters: ${complete} complete optimal trials and ${cases.length-complete} unavailable.`);
