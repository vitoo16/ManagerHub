import './register-typescript.mjs';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
const {parseNativeClubPlanning}=await import('../../apps/web/src/features/native-desktop/native-club-planning-contract.ts');
const cases=JSON.parse(await readFile(process.argv[2],'utf8'));
for(const {selection,request,response,expected} of cases){
  const actual=parseNativeClubPlanning(response,selection,request);
  assert.deepEqual(actual,expected,JSON.stringify(request));
  assert.throws(()=>parseNativeClubPlanning({...response,id:'999999'},selection,request));
  assert.throws(()=>parseNativeClubPlanning({...response,clubUid:0},selection,request));
  assert.throws(()=>parseNativeClubPlanning({...response,mode:selection.context.mode==='realism'?'editor':'realism'},selection,request));
  const malformed=structuredClone(response);
  if(request.kind==='search'){
    if(malformed.data.length){
      malformed.data[0].actualCa=200;
      assert.throws(()=>parseNativeClubPlanning(malformed,selection,request));
    }
  }else if(request.kind==='runway'){
    malformed.data.rows[0].actualCa=200;
    assert.throws(()=>parseNativeClubPlanning(malformed,selection,request));
  }else{
    malformed.data.lineup.rosterAfter++;
    assert.throws(()=>parseNativeClubPlanning(malformed,selection,request));
  }
}
console.log(`${cases.length} decoded native club planning results matched TypeScript oracle and strict wire parser`);
