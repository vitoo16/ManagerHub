import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { invoke } from '@tauri-apps/api/core';
import { emptyDevelopmentLibrary } from '@managerhub/domain';
import { nativeDevelopmentStorage } from './native-development-storage';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
const binding = { scope: 'a'.repeat(64), revision: 'b'.repeat(64) };
const raw = JSON.stringify(emptyDevelopmentLibrary(binding));
const rawToken = Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256', new TextEncoder().encode(raw))), byte => byte.toString(16).padStart(2, '0')).join('');
const snapshot = (value: string | null) => ({ ...binding, raw: value, token: value === null ? null : rawToken });
const storage = nativeDevelopmentStorage('revision-1', 1001);
const mock = vi.mocked(invoke);
const current = () => true;

beforeEach(() => vi.resetAllMocks());
afterEach(() => vi.unstubAllGlobals());

describe('native development library storage', () => {
  it('reads a native snapshot with the exact v1 binding and token', async () => {
    mock.mockResolvedValue(snapshot(raw));
    expect(await storage.read(binding, current)).toEqual({ raw, token: snapshot(raw).token });
    expect(mock).toHaveBeenCalledWith('read_native_development_library', {id:'revision-1',uid:1001});
  });
  it('writes with explicit expected token, revision and player only', async () => {
    mock.mockResolvedValue(snapshot(raw));
    expect(await storage.write(binding, raw, null, current)).toEqual({raw,token:snapshot(raw).token});
    expect(mock).toHaveBeenLastCalledWith('write_native_development_library', {id:'revision-1',uid:1001,revision:binding.revision,expected:null,raw});
    await storage.write(binding,raw,snapshot(raw).token,current);
    expect(mock).toHaveBeenLastCalledWith('write_native_development_library', {id:'revision-1',uid:1001,revision:binding.revision,expected:snapshot(raw).token,raw});
  });
  it('keeps absence distinct from malformed or mismatched native data', async () => {
    mock.mockResolvedValueOnce(snapshot(null));
    expect(await storage.read(binding,current)).toEqual({raw:null,token:null});
    for(const value of [
      {...snapshot(raw),scope:'c'.repeat(64)}, {...snapshot(raw),revision:'c'.repeat(64)},
      {...snapshot(raw),token:'c'.repeat(64)}, {...snapshot(raw),extra:true},
      {...snapshot(null),token:'c'.repeat(64)},snapshot('broken')
    ]) {
      mock.mockResolvedValueOnce(value);
      await expect(storage.read(binding,current)).rejects.toThrow();
    }
  });
  it('never retries conflict or ambiguous I/O failures', async () => {
    mock.mockRejectedValueOnce('storage_conflict').mockRejectedValueOnce('io');
    await expect(storage.write(binding,raw,null,current)).rejects.toBe('storage_conflict');
    await expect(storage.write(binding,raw,null,current)).rejects.toBe('io');
    expect(mock).toHaveBeenCalledTimes(2);
  });
  it('rejects stale replies and malformed or oversized outgoing data', async () => {
    let valid=true;
    mock.mockImplementationOnce(async()=>{valid=false;return snapshot(raw);});
    await expect(storage.read(binding,()=>valid)).rejects.toThrow('stale_selection');
    await expect(storage.write(binding,'é'.repeat(64001),null,current)).rejects.toThrow();
    await expect(storage.write(binding,raw,'invalid',current)).rejects.toThrow();
    await expect(storage.write(binding,raw,null,()=>false)).rejects.toBe('cancelled');
    expect(mock).toHaveBeenCalledTimes(1);
  });
  it('rejects a write response that omits or changes a requested record', async () => {
    const planned={...emptyDevelopmentLibrary(binding),records:[{
      id:'a1',name:'Plan',savedAt:'2026-12-01T12:34:56.789Z',revision:binding.revision,
      scenario:{target:{position:'MC',roleId:'central-midfielder',duty:'support'},benchmark:16,overrides:{},locked:[]}
    }]};
    mock.mockResolvedValueOnce(snapshot(raw)).mockResolvedValueOnce(snapshot(null));
    await expect(storage.write(binding,JSON.stringify(planned),null,current)).rejects.toThrow();
    await expect(storage.write(binding,raw,null,current)).rejects.toThrow();
  });
});
