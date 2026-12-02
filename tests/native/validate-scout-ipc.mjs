import './register-typescript.mjs';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
const { parseNativeScout } = await import('../../apps/web/src/features/native-desktop/native-scout-contract.ts');
const fixtures=JSON.parse(await readFile(process.argv[2],'utf8'));
let count=0;
for(const {selection,cases} of fixtures){
  for(const {request,response,expected} of cases){
    const actual=parseNativeScout(response,selection,request);
    // Rust uses invariant lexical ties; UI enables locale ordering for equal slot scores.
    if(request.kind==='club'){
      for(const data of [actual,expected])data.slotNeed.candidates.sort((a,b)=>a.candidateId.localeCompare(b.candidateId));
    }
    assert.deepEqual(actual,expected,JSON.stringify(request));
    assert.throws(()=>parseNativeScout({...response,id:'999999'},selection,request));
    assert.throws(()=>parseNativeScout({...response,mode:selection.context.mode==='realism'?'editor':'realism'},selection,request));
    assert.throws(()=>parseNativeScout({...response,data:{...response.data,actualCa:200}},selection,request));
    if(request.kind==='roles'&&response.data.rows.length) {
      const malformed=structuredClone(response);
      malformed.data.rows[0].result.evidence.push({attribute:'professionalism',value:20,weight:1});
      assert.throws(()=>parseNativeScout(malformed,selection,request));
    }
    count++;
  }
}
console.log(`${count} decoded native scouting results matched the TypeScript oracle and strict wire parser`);
