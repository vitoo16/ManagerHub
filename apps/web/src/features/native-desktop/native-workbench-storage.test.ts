import { describe, expect, it, vi } from 'vitest';
import { invoke } from '@tauri-apps/api/core';
import { localContentSha256, localTextSha256 } from '@managerhub/domain/local-content-hash';
import { encodeFootballWorkbench, makeWorkbenchRecord } from '@managerhub/domain';
import { changeNativeWorkbench, parseNativeWorkbench, readNativeWorkbench, readLegacyWorkbenchBinding, type NativeWorkbenchBinding } from './native-workbench-storage';

vi.mock('@tauri-apps/api/core',()=>({invoke:vi.fn()}));
const context = {
  selected:{id:'1',source:{sha256:'a'.repeat(64)},context:{managedClub:{uid:23}}},
  active:'A',plan:{formation:'4-3-3',lockedSlots:{},excludedPlayerIds:[]},
  solution:{complete:true,lineup:Array.from({length:11},(_,i)=>({slot:{id:'slot'+i},playerId:'player'+i}))}
} as unknown as NativeWorkbenchBinding;

async function response() {
  return {id:'1',scope:await localContentSha256(['managerhub.native-workbench.scope.v1','a'.repeat(64),23,'A'],256),
    revision:'b'.repeat(64),starterIds:context.solution.lineup.map(r=>r.playerId),
    lineup:Object.fromEntries(context.solution.lineup.map(r=>[r.slot.id,r.playerId])),leaderIds:['player0'],raw:null,token:null};
}
describe('native workbench storage',()=>{
  it('accepts only the exact source and slot assignments',async()=>{
    const value=await response();
    expect((await parseNativeWorkbench(value,context,'training')).records).toEqual([]);
    for(const bad of [{...value,id:'2'},{...value,scope:'c'.repeat(64)},{...value,lineup:{...value.lineup,slot0:'player1',slot1:'player0'}},
      {...value,starterIds:[...value.starterIds.slice(1),'foreign']},{...value,leaderIds:['foreign']},{...value,token:'a'.repeat(64)}]){
      await expect(parseNativeWorkbench(bad,context,'training')).rejects.toThrow('invalid_native_workbench');
    }
  });
  it('checks digest and canonical payload',async()=>{
    const value=await response();
    const previous=await parseNativeWorkbench(value,context,'training');
    const record=makeWorkbenchRecord('training',previous.binding,14,'one','2026-12-03T00:00:00.000Z');
    const raw=encodeFootballWorkbench([record],'training',previous.binding);
    const token=await localTextSha256(raw,288000);
    expect((await parseNativeWorkbench({...value,raw,token},context,'training')).records).toEqual([record]);
    await expect(parseNativeWorkbench({...value,raw,token:'0'.repeat(64)},context,'training')).rejects.toThrow();
    const malformed=raw.replace('"value":14','"value":99');
    await expect(parseNativeWorkbench({...value,raw:malformed,token:await localTextSha256(malformed,288000)},context,'training')).rejects.toThrow();
  });
  it('rejects an acknowledgement that did not make the exact requested change',async()=>{
    const value=await response();
    vi.mocked(invoke).mockResolvedValue(value);
    const previous=await readNativeWorkbench(context,'training',()=>true);
    const record=makeWorkbenchRecord('training',previous.binding,14,'one','2026-12-03T00:00:00.000Z');
    const raw=encodeFootballWorkbench([record],'training',previous.binding);
    const token=await localTextSha256(raw,288000);
    const change={action:'save' as const,recordId:record.id,savedAt:record.savedAt,value:record.value};
    await expect(changeNativeWorkbench(context,'training',previous,change,[record],()=>true)).rejects.toThrow('invalid_native_workbench_ack');
    vi.mocked(invoke).mockResolvedValue({...value,raw,token});
    expect((await changeNativeWorkbench(context,'training',previous,change,[record],()=>true)).records).toEqual([record]);
    expect(invoke).toHaveBeenLastCalledWith('change_native_workbench',{id:'1',request:{kind:'training',active:'A',plan:context.plan},expectedRevision:previous.binding.revision,expectedToken:null,change});
  });
  it('accepts migration proof only for the current source, club, plan and native revision',async()=>{
    const p=await parseNativeWorkbench(await response(),context,'training');
    const legacyScope=await localContentSha256(['decoded_save','a'.repeat(64),23,'A'],256);
    const proof={id:'1',scope:p.binding.scope,revision:p.binding.revision,legacyScope,legacyRevision:'e'.repeat(64)};
    vi.mocked(invoke).mockResolvedValue(proof);
    expect(await readLegacyWorkbenchBinding(context,'training',p,()=>true)).toMatchObject({scope:legacyScope,revision:proof.legacyRevision,starterIds:p.binding.starterIds});
    expect(invoke).toHaveBeenLastCalledWith('read_native_workbench_legacy_binding',{id:'1',request:{kind:'training',active:'A',plan:context.plan}});
    for(const bad of [{...proof,id:'2'},{...proof,scope:'c'.repeat(64)},{...proof,revision:'d'.repeat(64)},
      {...proof,legacyScope:'f'.repeat(64)},{...proof,legacyRevision:'not-a-digest'},{...proof,ca:150}]){
      vi.mocked(invoke).mockResolvedValue(bad);
      await expect(readLegacyWorkbenchBinding(context,'training',p,()=>true)).rejects.toThrow('invalid_native_workbench_legacy_binding');
    }
  });
  it('does not retry storage conflicts or cancelled calls',async()=>{
    const value=await response();
    const previous=await parseNativeWorkbench(value,context,'training');
    vi.mocked(invoke).mockClear().mockRejectedValue('storage_conflict');
    const change={action:'remove' as const,recordId:'one'};
    await expect(changeNativeWorkbench(context,'training',previous,change,[],()=>true)).rejects.toBe('storage_conflict');
    await expect(readNativeWorkbench(context,'training',()=>false)).rejects.toBe('cancelled');
    expect(invoke).toHaveBeenCalledTimes(1);
  });
});
