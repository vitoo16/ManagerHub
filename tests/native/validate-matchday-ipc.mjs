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
    if(request.kind==='opponent')bad.data.club.playerCount=0;
    if(request.kind==='opponent_search')bad.data.push({uid:selection.context.managedClub.uid,fullName:'fake',shortName:'fake',playerCount:1});
    assert.throws(()=>parseNativeMatchday(bad,selection,read));
  }
}
console.log(`${cases.length} decoded native Matchday results matched TypeScript oracle and strict wire parser`);
console.log(Object.fromEntries(['contingency','leadership','opponent','opponent_search'].map(kind=>[kind,cases.filter(row=>row.request.kind===kind).length])));
assert(cases.some(row=>row.request.kind==='contingency'&&row.expected.solution.complete));
assert(cases.some(row=>row.request.kind==='contingency'&&!row.expected.solution.complete));
assert(cases.some(row=>row.request.kind==='opponent_search'&&row.expected.length===24));
