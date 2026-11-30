import { beforeEach, describe, expect, it, vi } from 'vitest';
import { nativeSelection, nativeSelectionError } from './native-transport';
import { invoke } from '@tauri-apps/api/core';
import { parseNativePage, parseNativeSelection } from './native-contract';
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
    const counts = { players: 1, staff: 0, humans: 0, clubs: 0, teams: 0, stadiums: 0, nations: 0, competitions: 0, cities: 0, awards: 0, injuries: 0, derbies: 0, currencies: 0, languages: 0, totalPersons: 1 };
    const database = { gameDbVersion: 0x774, headerGameDate: null, counts, checksumVerified: false };
    const value = { id: '1', source: { path: 'C:/career.fm', fileName: 'career.fm', size: 100, sha256: 'a'.repeat(64),
      compressed: true, memberCount: 3, summary: null, database, writeCapability: false } };
    expect(parseNativeSelection(value)).toEqual(value);
    expect(() => parseNativeSelection({ ...value, source: { ...value.source, writeCapability: true } })).toThrow();
    expect(() => parseNativeSelection({ ...value, source: { ...value.source, players: [] } })).toThrow();
    expect(() => parseNativeSelection({ ...value, id: '0' })).toThrow();
    expect(() => parseNativeSelection({ ...value, source: { ...value.source, database: { ...database, counts: { ...counts, players: -1 } } } })).toThrow();
  });

  it('binds bounded identity responses to the requested selection, entity kind and page', async () => {
    const first = { uid: 5, rowId: 1, name: 'Player', clubUid: null };
    const page = { id: '7', kind: 'player', total: 1, offset: 0, records: [first] };
    vi.mocked(invoke).mockResolvedValueOnce(page);
    await expect(nativeSelection.page('7', 'player', 0, 50)).resolves.toEqual(page);
    expect(invoke).toHaveBeenCalledWith('query_native_identities', { id: '7', kind: 'player', offset: 0, limit: 50 });
    expect(() => parseNativePage({ ...page, id: '8' }, '7', 'player', 0, 50)).toThrow();
    expect(() => parseNativePage({ ...page, records: [{ ...first, actualCa: 180 }] }, '7', 'player', 0, 50)).toThrow();
    expect(() => parseNativePage({ ...page, total: 2, records: [first, first] }, '7', 'player', 0, 50)).toThrow();
    expect(() => parseNativePage(page, '7', 'staff', 0, 50)).toThrow();
    expect(() => parseNativePage(page, '7', 'player', 0, 101)).toThrow();
  });

  it('requests a public person detail without a renderer-controlled visibility mode', async () => {
    const staff = { id: '7', kind: 'staff', record: { identity: { uid: 5, rowId: 1, name: 'Staff', clubUid: null },
      birthDate: null, calendarAge: null, teamType: null, primaryNationUid: null, birthCityUid: null, teamUid: null, isHuman: false, contract: null, attributes: null } };
    vi.mocked(invoke).mockResolvedValueOnce(staff);
    await expect(nativeSelection.person('7', 'staff', 5)).resolves.toEqual(staff);
    expect(invoke).toHaveBeenCalledWith('query_native_person', { id: '7', kind: 'staff', uid: 5 });
    for (const record of [{ ...staff.record, private: null }, { ...staff.record, staffCa: 200 },
      { ...staff.record, attributes: { attacking: 21 } }, { ...staff.record, identity: { ...staff.record.identity, uid: 6 } }]) {
      vi.mocked(invoke).mockResolvedValueOnce({ ...staff, record });
      await expect(nativeSelection.person('7', 'staff', 5)).rejects.toThrow('Malformed native person detail');
    }
  });

  it('localizes every structured native failure without displaying private paths', () => {
    const errors = ['busy', 'cancelled', 'invalid_path', 'source_changed', 'stale_selection',
      'id_exhausted', 'io', 'invalid_query', { decode: 'unsupported_db_version' }, { decode: 'missing_game_db' }, { decode: 'size_limit_exceeded' }, { decode: 'invalid_signature' },
      { decode: 'unsupported_container' }, { decode: 'corrupt_directory' }, { decode: 'corrupt_member' },
      { decode: 'corrupt_database' }, { decode: 'tampered_checksum' }, { decode: 'io' }, 'C:\\private\\career.fm'];
    for (const error of errors) {
      expect(nativeVi).toHaveProperty(nativeSelectionError(error));
    }
    expect(nativeSelectionError('C:\\private\\career.fm')).not.toContain('career.fm');
  });
});
