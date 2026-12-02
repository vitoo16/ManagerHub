import {afterEach,beforeEach,describe,expect,it,vi} from 'vitest';
import {invoke} from '@tauri-apps/api/core';
import {forgetNativeArtifact,restoreNativeArtifact,saveNativeArtifact} from './native-artifact-storage';
import type {NativeSourceSelection} from './native-contract';

vi.mock('@tauri-apps/api/core',()=>({invoke:vi.fn()}));
const selected={id:'41'} as NativeSourceSelection;
const kind='squad_plans';
const legacyKey='old-key';
const current=()=>true;
const validate=(raw:string)=>JSON.parse(raw);
const getItem=vi.fn(),setItem=vi.fn(),removeItem=vi.fn();
const mock=vi.mocked(invoke);

beforeEach(()=>{
  vi.resetAllMocks();
  vi.stubGlobal('localStorage',{getItem,setItem,removeItem});
});
afterEach(()=>vi.unstubAllGlobals());

describe('native user artifact persistence',()=>{
  it('uses only native storage when a record is present',async()=>{
    mock.mockResolvedValue('{"active":"B"}');
    const confirm=vi.fn();
    expect(await restoreNativeArtifact(selected,kind,legacyKey,validate,current,confirm)).toEqual({active:'B'});
    expect(mock).toHaveBeenCalledWith('read_native_artifact',{id:'41',kind});
    expect(getItem).not.toHaveBeenCalled();
    expect(confirm).not.toHaveBeenCalled();
  });
  it('copies only with confirmation, never removes or changes the old value',async()=>{
    mock.mockResolvedValueOnce(null).mockResolvedValueOnce(undefined);
    getItem.mockReturnValue('{"active":"A"}');
    expect(await restoreNativeArtifact(selected,kind,legacyKey,validate,current,()=>true)).toEqual({active:'A'});
    expect(mock).toHaveBeenLastCalledWith('write_native_artifact',{id:'41',kind,raw:'{"active":"A"}',importOnly:true});
    expect(setItem).not.toHaveBeenCalled();
    expect(removeItem).not.toHaveBeenCalled();
  });
  it('a declined migration performs no write',async()=>{
    mock.mockResolvedValue(null);
    getItem.mockReturnValue('{"active":"A"}');
    await expect(restoreNativeArtifact(selected,kind,legacyKey,validate,current,()=>false)).rejects.toBe('legacy_import_declined');
    expect(mock).toHaveBeenCalledTimes(1);
  });
  it('never falls back on a corrupt or unavailable native record',async()=>{
    mock.mockRejectedValueOnce('io').mockResolvedValueOnce('broken');
    const confirm=vi.fn();
    await expect(restoreNativeArtifact(selected,kind,legacyKey,validate,current,confirm)).rejects.toBe('io');
    await expect(restoreNativeArtifact(selected,kind,legacyKey,validate,current,confirm)).rejects.toThrow();
    expect(getItem).not.toHaveBeenCalled();
    expect(confirm).not.toHaveBeenCalled();
  });
  it('rejects conflicts and leaves the old browser record intact',async()=>{
    mock.mockResolvedValueOnce(null).mockRejectedValueOnce('storage_conflict');
    getItem.mockReturnValue('{"active":"B"}');
    await expect(restoreNativeArtifact(selected,kind,legacyKey,validate,current,()=>true)).rejects.toBe('storage_conflict');
    expect(mock).toHaveBeenCalledTimes(2);
    expect(removeItem).not.toHaveBeenCalled();
  });
  it('rejects stale and oversized requests without a write',async()=>{
    mock.mockImplementationOnce(async()=>{valid=false;return null;});
    let valid=true;
    await expect(restoreNativeArtifact(selected,kind,legacyKey,validate,()=>valid,()=>true)).rejects.toThrow('stale_selection');
    await expect(saveNativeArtifact(selected,kind,'é'.repeat(7000),current)).rejects.toThrow();
    await expect(forgetNativeArtifact(selected,kind,()=>false)).rejects.toThrow();
    expect(mock).toHaveBeenCalledTimes(1);
    expect(getItem).not.toHaveBeenCalled();
  });
  it('native explicit save and forget do not touch browser storage',async()=>{
    await saveNativeArtifact(selected,kind,'{"active":"B"}',current);
    await forgetNativeArtifact(selected,kind,current);
    expect(mock).toHaveBeenNthCalledWith(1,'write_native_artifact',{id:'41',kind,raw:'{"active":"B"}',importOnly:false});
    expect(mock).toHaveBeenNthCalledWith(2,'forget_native_artifact',{id:'41',kind});
    expect(setItem).not.toHaveBeenCalled();
    expect(removeItem).not.toHaveBeenCalled();
  });
});
