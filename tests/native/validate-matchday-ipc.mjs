import './register-typescript.mjs';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
const {parseNativeMatchday}=await import('../../apps/web/src/features/native-desktop/native-matchday-contract.ts');
const cases=JSON.parse(await readFile(process.argv[2],'utf8'));
for(const {selection,request,baseline,response,expected} of cases){
  const read={request,baseline};
  assert.deepEqual(parseNativeMatchday(response,selection,read),expected,JSON.stringify(request));
  for(const bad of [{id:'99999'},{clubUid:0},{mode:'editor'},{request:{...request,extra:true}}]){
    assert.throws(()=>parseNativeMatchday({...response,...bad},selection,read));
  }
  if(response.data!==null){
    const bad=structuredClone(response);
    if(request.kind==='contingency')bad.data.releasedPins.push('forged-slot');
    if(request.kind==='leadership')bad.data.rows[0].actualPa=200;
    if(request.kind==='training')bad.data.rows[0].nativeId+=1;
    if(request.kind==='review')bad.data.intendedLineup[0].name='forged';
    if(request.kind==='briefing')bad.data.prospectsWithFit=bad.data.prospects+1;
    if(request.kind==='opponent')bad.data.club.playerCount=0;
    if(request.kind==='opponent_search')bad.data.push({uid:selection.context.managedClub.uid,fullName:'fake',shortName:'fake',playerCount:1});
    assert.throws(()=>parseNativeMatchday(bad,selection,read));
  }
}
console.log(`${cases.length} decoded native Matchday results matched TypeScript oracle and strict wire parser`);
console.log(Object.fromEntries(['contingency','leadership','opponent','opponent_search','training','review','briefing'].map(kind=>[kind,cases.filter(row=>row.request.kind===kind).length])));
assert(cases.some(row=>row.request.kind==='contingency'&&row.expected.solution.complete));
assert(cases.some(row=>row.request.kind==='contingency'&&!row.expected.solution.complete));
assert(cases.some(row=>row.request.kind==='opponent_search'&&row.expected.length===24));

for(const {selection,request,baseline,response} of cases.filter(c=>c.response.data!==null)){
  if(request.kind==='training'){
    for(const corrupt of [data=>data.team[0].priority+=1,data=>data.rows[0].missing+=1,data=>data.benchmark=21,
      data=>data.rows[0].privateCa=200,data=>data.team.reverse()]){
      const bad=structuredClone(response);
      corrupt(bad.data);
      assert.throws(()=>parseNativeMatchday(bad,selection,{request,baseline}));
    }
  }
  if(request.kind==='briefing'){
    for(const corrupt of [
      data=>data.cautions=baseline.complete?null:1,
      data=>data.noScoredCandidate+=1,
      data=>data.prospects=selection.context.managedClub.playerCount+1,
      data=>data.unknownAge=selection.context.managedClub.playerCount+1,
      data=>data.contracts.missingWage=-1,
      data=>data.contracts.expired=selection.context.managedClub.playerCount+1,
      data=>data.contracts.knownWage=Number.MAX_SAFE_INTEGER,
      data=>data.actualPa=200
    ]){
      const bad=structuredClone(response);corrupt(bad.data);
      assert.throws(()=>parseNativeMatchday(bad,selection,{request,baseline}));
    }
  }
  if(request.kind==='review'){
    for(const corrupt of [data=>data.verification='verified',data=>data.fileName='other.fm',data=>data.clubName='forged',
      data=>data.observations={goalsFor:2},data=>data.intendedLineup.reverse()]){
      const bad=structuredClone(response);corrupt(bad.data);
      assert.throws(()=>parseNativeMatchday(bad,selection,{request,baseline}));
    }
  }
}
assert(cases.some(row=>row.request.kind==='training'&&row.expected?.rows.length===11));
assert(cases.some(row=>row.request.kind==='training'&&row.expected===null));
assert(cases.some(row=>row.request.kind==='review'&&row.expected?.intendedLineup.length===11));
assert(cases.some(row=>row.request.kind==='review'&&row.expected===null));

const briefing=cases.filter(row=>row.request.kind==='briefing');
assert(briefing.some(row=>row.baseline.complete&&row.response.data.cautions>0));
assert(briefing.some(row=>!row.baseline.complete&&row.response.data.cautions===null));
assert(briefing.some(row=>row.response.data.prospects>0&&row.response.data.prospectsWithFit>0));
assert(briefing.some(row=>row.response.data.contracts.missingWage>0));
