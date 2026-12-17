import { describe, expect, it, vi } from 'vitest';
import { invoke } from '@tauri-apps/api/core';
import { nativeRecovery, parseRecoveryStatus } from './native-recovery';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));

describe('native recovery inventory status boundary', () => {
  it('only invokes the two argument-free, read-only commands', async () => {
    vi.mocked(invoke).mockResolvedValueOnce({ state: 'not_initialized' });
    vi.mocked(invoke).mockResolvedValueOnce({ state: 'scanning' });
    await expect(nativeRecovery.status()).resolves.toEqual({ state: 'not_initialized' });
    await expect(nativeRecovery.refresh()).resolves.toEqual({ state: 'scanning' });
    expect(vi.mocked(invoke).mock.calls).toEqual([['native_recovery_status'], ['refresh_native_recovery']]);
  });

  it('keeps missing, empty, unverified and blocked evidence distinct', () => {
    for (const value of [
      {state: 'not_checked'}, {state: 'scanning'}, {state: 'not_initialized'}, {state: 'empty'},
      {state: 'attention_required', entries: 1}, {state: 'attention_required', entries: 32},
      ...['invalid_namespace', 'unsupported_entry', 'entry_limit', 'changed', 'unavailable', 'interrupted'].map(reason => ({state: 'blocked', reason})),
    ]) expect(parseRecoveryStatus(value)).toEqual(value);
  });

  it('rejects unbounded, unknown, path-bearing or authority-bearing responses', () => {
    for (const value of [
      null, [], 'empty', {state: 'restored'}, {state: 'empty', path: 'C:/career.fm'},
      {state: 'empty', writeCapability: true}, {state: 'attention_required', entries: 0},
      {state: 'attention_required', entries: 33}, {state: 'attention_required', entries: 1.5},
      {state: 'attention_required', entries: '1'}, {state: 'attention_required', entries: 1, path: 'C:/career.fm'},
      {state: 'blocked', reason: 'ok'}, {state: 'blocked', reason: 'changed', token: 'restore'},
    ]) expect(() => parseRecoveryStatus(value)).toThrow();
  });
});
