import './register-typescript.mjs';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
const { validateNativeSquadPlansResponse } = await import('../../apps/web/src/features/native-desktop/native-squad-contract.ts');
const { selection, plans:[A,B], response } = JSON.parse(await readFile(process.argv[2],'utf8'));
const plans={A,B};
validateNativeSquadPlansResponse(response,selection,plans);
for(const malformed of [
  {...response,id:'999999'}, {...response,mode:'editor'}, {...response,clubUid:1},
  {...response,plans:[B,A]}, {...response,actualCa:200},
  {...response,plans:[{...A,lockedSlots:{}},B]},
  {...response,plans:[A,{...B,excludedPlayerIds:[]}]}
]) assert.throws(()=>validateNativeSquadPlansResponse(malformed,selection,plans));
console.log('Actual native saved-plan validation echo accepted; seven corrupted echoes rejected');
