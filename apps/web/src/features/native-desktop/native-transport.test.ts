import { beforeEach, describe, expect, it, vi } from 'vitest';
import { nativeSelection, nativeSelectionError } from './native-transport';
import { invoke } from '@tauri-apps/api/core';
import { parseNativeSelection } from './native-contract';
import nativeVi from '../../i18n/native-desktop-vi';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));

describe('native selection IPC boundary', () => {
  beforeEach(() => { vi.clearAllMocks(); vi.mocked(invoke).mockResolvedValue(null); });

  it('has no path, binary or writer command from the renderer', async () => {
    await nativeSelection.get();
    await nativeSelection.pick();
    await nativeSelection.close('7');
    await nativeSelection.cancel();
    expect(vi.mocked(invoke).mock.calls).toEqual([
      ['selected_save'], ['pick_save'], ['close_selected', { id: '7' }], ['cancel_selection']
    ]);
  });

  it('rejects extra data and any write-enabled native response', () => {
    const value = { id: '1', source: { path: 'C:/career.fm', fileName: 'career.fm', size: 100, sha256: 'a'.repeat(64),
      compressed: true, memberCount: 3, summary: null, writeCapability: false } };
    expect(parseNativeSelection(value)).toEqual(value);
    expect(() => parseNativeSelection({ ...value, source: { ...value.source, writeCapability: true } })).toThrow();
    expect(() => parseNativeSelection({ ...value, source: { ...value.source, players: [] } })).toThrow();
    expect(() => parseNativeSelection({ ...value, id: '0' })).toThrow();
  });

  it('localizes every structured native failure without displaying private paths', () => {
    const errors = ['busy', 'cancelled', 'invalid_path', 'source_changed', 'stale_selection',
      'id_exhausted', 'io', { decode: 'size_limit_exceeded' }, { decode: 'invalid_signature' },
      { decode: 'unsupported_container' }, { decode: 'corrupt_directory' }, { decode: 'corrupt_member' },
      { decode: 'corrupt_database' }, { decode: 'tampered_checksum' }, { decode: 'io' }, 'C:\\private\\career.fm'];
    for (const error of errors) {
      expect(nativeVi).toHaveProperty(nativeSelectionError(error));
    }
    expect(nativeSelectionError('C:\\private\\career.fm')).not.toContain('career.fm');
  });
});
