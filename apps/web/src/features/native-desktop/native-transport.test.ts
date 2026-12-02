import { beforeEach, describe, expect, it, vi } from 'vitest';
import { nativeSelection, nativeSelectionError } from './native-transport';
import { invoke } from '@tauri-apps/api/core';
import { DEFAULT_NATIVE_QUERY, parseNativePage, parseNativeSelection } from './native-contract';
import { analyzeRoles, type PlayerExport } from '@managerhub/domain';
import nativeVi from '../../i18n/native-desktop-vi';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));

describe('native selection IPC boundary', () => {
  beforeEach(() => { vi.clearAllMocks(); vi.mocked(invoke).mockResolvedValue(null); });

  it('has no path, binary or writer command from the renderer', async () => {
    await nativeSelection.get();
    await nativeSelection.pick();
    await nativeSelection.attachLanguage('7');
    await nativeSelection.setContext('7', 'editor', 9001);
    await nativeSelection.close('7');
    await nativeSelection.cancel();
    expect(vi.mocked(invoke).mock.calls).toEqual([
      ['selected_save'], ['pick_save'], ['pick_language_db', { id: '7' }], ['set_native_context', { id: '7', mode: 'editor', managedClubUid: 9001 }], ['close_selected', { id: '7' }], ['cancel_selection']
    ]);
  });

  it('passes only an expected digest for cache rebuild and validates it before invoking', async () => {
    await expect(nativeSelection.pick('a'.repeat(64))).resolves.toBeNull();
    expect(invoke).toHaveBeenCalledExactlyOnceWith('pick_save', {expectedSha256: 'a'.repeat(64)});
    for (const invalid of ['C:/career.fm', 'A'.repeat(64), 'a'.repeat(63), 'g'.repeat(64)]) {
      await expect(nativeSelection.pick(invalid)).rejects.toBe('invalid_query');
    }
    expect(invoke).toHaveBeenCalledTimes(1);
    vi.mocked(invoke).mockRejectedValueOnce('source_mismatch');
    await expect(nativeSelection.pick('b'.repeat(64))).rejects.toBe('source_mismatch');
  });

  it('rejects extra data and any write-enabled native response', async () => {
    const counts = { players: 1, staff: 0, humans: 0, clubs: 0, teams: 0, stadiums: 0, nations: 0, competitions: 0, cities: 0, awards: 0, injuries: 0, derbies: 0, currencies: 0, languages: 0, totalPersons: 1 };
    const database = { gameDbVersion: 0x774, headerGameDate: null, counts, checksumVerified: false };
    const value = { id: '1', sessionId: '1', draftPending: false, draft: null, context: { mode: 'realism', managedClub: null }, source: { path: 'C:/career.fm', fileName: 'career.fm', size: 100, sha256: 'a'.repeat(64),
      compressed: true, memberCount: 3, summary: null, database, managedHumans: [], languageDb: null, writeCapability: false } };
    expect(parseNativeSelection(value)).toEqual(value);
    vi.mocked(invoke).mockResolvedValueOnce(value);
    await expect(nativeSelection.pick('a'.repeat(64))).resolves.toEqual(value);
    vi.mocked(invoke).mockResolvedValueOnce(value);
    await expect(nativeSelection.pick('b'.repeat(64))).rejects.toBe('source_mismatch');
    expect(() => parseNativeSelection({ ...value, sessionId: '0' })).toThrow();
    expect(() => parseNativeSelection({ ...value, sessionId: '2' })).toThrow();
    expect(() => parseNativeSelection({ ...value, id: '18446744073709551616' })).toThrow();
    expect(() => parseNativeSelection({ ...value, context: { mode: 'editor', managedClub: { uid: 9001, name: 'Club', playerCount: 2 } } })).toThrow();
    expect(() => parseNativeSelection({ ...value, context: { ...value.context, mode: 'admin' } })).toThrow();
    expect(() => parseNativeSelection({ ...value, context: { mode: 'editor', managedClub: { uid: 9001, name: 'Club', playerCount: 0 } } })).toThrow();
    expect(() => parseNativeSelection({ ...value, source: { ...value.source, writeCapability: true } })).toThrow();
    expect(() => parseNativeSelection({ ...value, source: { ...value.source, players: [] } })).toThrow();
    expect(() => parseNativeSelection({ ...value, id: '0' })).toThrow();
    expect(() => parseNativeSelection({ ...value, source: { ...value.source, managedHumans: Array.from({ length: 257 }, () => ({})) } })).toThrow();
    const languageDb = { fileName: 'lang_db.dat', size: 100, sha256: 'b'.repeat(64), version: 0x774, languageId: 8 };
    expect(parseNativeSelection({ ...value, source: { ...value.source, languageDb } })?.source.languageDb).toEqual(languageDb);
    expect(() => parseNativeSelection({ ...value, source: { ...value.source, languageDb: { ...languageDb, path: 'private.dat' } } })).toThrow();
    expect(() => parseNativeSelection({ ...value, source: { ...value.source, database: { ...database, counts: { ...counts, players: -1 } } } })).toThrow();
  });

  it('binds draft field, preview and change pages to the revision, entity and canonical registry', async () => {
    const input = { kind: 'player', uid: 3, field: 'actualCa', value: 150 } as const;
    const field = { ...input, original: 120 };
    const fields = { id: '7', kind: 'player', uid: 3, fields: [field] };
    vi.mocked(invoke).mockResolvedValueOnce(fields);
    await expect(nativeSelection.draftFields('7', 'player', 3)).resolves.toEqual(fields);
    for (const rejected of [{ ...fields, id: '8' }, { ...fields, fields: [field, field] },
      { ...fields, fields: [{ ...field, field: 'unknown' }] }, { ...fields, fields: [{ ...field, value: 201 }] }]) {
      vi.mocked(invoke).mockResolvedValueOnce(rejected);
      await expect(nativeSelection.draftFields('7', 'player', 3)).rejects.toThrow();
    }
    const { value: after, ...base } = field;
    const change = { ...base, before: 120, after };
    const preview = { id: '7', token: '9', changes: [change] };
    vi.mocked(invoke).mockResolvedValueOnce(preview);
    await expect(nativeSelection.previewDraft('7', [input])).resolves.toEqual(preview);
    for (const rejected of [{ ...preview, token: '0' }, { ...preview, changes: [{ ...change, after: 151 }] },
      { ...preview, changes: [{ ...change, uid: 4 }] }, { ...preview, changes: [{ ...change, original: null }] }]) {
      vi.mocked(invoke).mockResolvedValueOnce(rejected);
      await expect(nativeSelection.previewDraft('7', [input])).rejects.toThrow();
    }
    const page = { id: '7', total: 1, offset: 0, changes: [field] };
    vi.mocked(invoke).mockResolvedValueOnce(page);
    await expect(nativeSelection.draftChanges('7', 0, 50)).resolves.toEqual(page);
    vi.mocked(invoke).mockResolvedValueOnce({ ...page, changes: [{ ...field, value: 120 }] });
    await expect(nativeSelection.draftChanges('7', 0, 50)).rejects.toThrow();
  });

  it('validates batch counts and only permits requested fields and preset targets', async () => {
    const request = { type: 'mass', kind: 'player', scope: { all: true, search: '', clubUid: null, maximumAge: null },
      fields: [{ field: 'actualCa', value: 150 }] } as const;
    const change = { kind: 'player', uid: 3, field: 'actualCa', original: 120, before: 120, after: 150 };
    const response = { id: '7', counts: { matched: 3, changed: 1, unavailable: 1, unchanged: 1 },
      preview: { id: '7', token: '9', changes: [change] } };
    vi.mocked(invoke).mockResolvedValueOnce(response);
    await expect(nativeSelection.previewBatchDraft('7', request)).resolves.toEqual(response);
    expect(invoke).toHaveBeenCalledWith('preview_native_batch_draft', { id: '7', request });
    for (const rejected of [
      { ...response, counts: { ...response.counts, matched: 2 } },
      { ...response, preview: null },
      { ...response, preview: { ...response.preview, changes: [change, change] } },
      { ...response, preview: { ...response.preview, changes: [{ ...change, kind: 'staff' }] } },
      { ...response, preview: { ...response.preview, changes: [{ ...change, after: 151 }] } },
      { ...response, preview: { ...response.preview, changes: [{ ...change, field: 'potentialAbility' }] } }
    ]) {
      vi.mocked(invoke).mockResolvedValueOnce(rejected);
      await expect(nativeSelection.previewBatchDraft('7', request)).rejects.toThrow();
    }
    const noop = { id: '7', counts: { matched: 3, changed: 0, unavailable: 1, unchanged: 2 }, preview: null };
    vi.mocked(invoke).mockResolvedValueOnce(noop);
    await expect(nativeSelection.previewBatchDraft('7', request)).resolves.toEqual(noop);
    const preset = { type: 'preset', kind: 'club', uid: 9001, preset: 'match_squad_ca_pa' } as const;
    vi.mocked(invoke).mockResolvedValueOnce(response);
    await expect(nativeSelection.previewBatchDraft('7', preset)).resolves.toEqual(response);
    vi.mocked(invoke).mockResolvedValueOnce(response);
    await expect(nativeSelection.previewBatchDraft('7', { ...preset, preset: 'inspire_team' })).rejects.toThrow();
  });

  it('rejects stale, widened or write-capable ability diagnostics', async () => {
    const source = { ca: 130, pa: 160, remainingPotential: 30, recommendedCa: null, remainingRcaBudget: null,
      autoMatchAvailable: false, advisoryRca: 90, caMinusAdvisoryRca: 40, paMinusAdvisoryRca: 70,
      exceedsPotentialAbility: false, rcaDiagnostics: { status: 'evaluated', profile: { profileId: 'FM2013-research-v2', edition: 'FM2013' },
        selectedPosition: 'ST', positionSelectionBasis: 'natural-20', observedWeightCoverage: 1,
        candidateScores: [{ isFallbackMapping: false }], foot: { weakerFootRating: 10, weakerFootWeight: 7.5 } } };
    const response = { id: '7', uid: 3, previewToken: null, source, draft: null, proposed: null };
    vi.mocked(invoke).mockResolvedValueOnce(response);
    await expect(nativeSelection.abilityBudget('7', 3)).resolves.toEqual(response);
    expect(invoke).toHaveBeenCalledWith('query_native_ability_budget', { id: '7', uid: 3, previewToken: null });
    for (const rejected of [
      { ...response, uid: 4 }, { ...response, previewToken: '99' }, { ...response, proposed: source },
      { ...response, source: { ...source, autoMatchAvailable: true } },
      { ...response, source: { ...source, recommendedCa: 90 } },
      { ...response, source: { ...source, remainingPotential: 31 } },
      { ...response, source: { ...source, rcaDiagnostics: { ...source.rcaDiagnostics, observedWeightCoverage: 0.6 } } },
      { ...response, source: { ...source, rcaDiagnostics: { ...source.rcaDiagnostics, hiddenPlaying: {} } } }
    ]) {
      vi.mocked(invoke).mockResolvedValueOnce(rejected);
      await expect(nativeSelection.abilityBudget('7', 3)).rejects.toThrow();
    }
    const proposed = { ...response, previewToken: '9', proposed: { ...source, ca: 180, remainingPotential: -20, caMinusAdvisoryRca: 90 } };
    vi.mocked(invoke).mockResolvedValueOnce(proposed);
    await expect(nativeSelection.abilityBudget('7', 3, '9')).resolves.toEqual(proposed);
  });

  it('binds bounded identity responses to the requested selection, entity kind and page', async () => {
    const first = { uid: 5, rowId: 1, name: 'Player', clubUid: null };
    const page = { id: '7', kind: 'player', total: 1, offset: 0, query: DEFAULT_NATIVE_QUERY, records: [first] };
    vi.mocked(invoke).mockResolvedValueOnce(page);
    await expect(nativeSelection.page('7', 'player', 0, 50)).resolves.toEqual(page);
    expect(invoke).toHaveBeenCalledWith('query_native_identities', { id: '7', kind: 'player', offset: 0, limit: 50, query: DEFAULT_NATIVE_QUERY });
    expect(() => parseNativePage({ ...page, id: '8' }, '7', 'player', 0, 50)).toThrow();
    expect(() => parseNativePage({ ...page, records: [{ ...first, actualCa: 180 }] }, '7', 'player', 0, 50)).toThrow();
    expect(() => parseNativePage({ ...page, total: 2, records: [first, first] }, '7', 'player', 0, 50)).toThrow();
    expect(() => parseNativePage(page, '7', 'staff', 0, 50)).toThrow();
    expect(() => parseNativePage(page, '7', 'player', 0, 101)).toThrow();
    const query = { ...DEFAULT_NATIVE_QUERY, clubUid: 9001, sort: 'uid_desc' as const };
    const filtered = { ...page, query, records: [{ ...first, clubUid: 9001 }] };
    vi.mocked(invoke).mockResolvedValueOnce(filtered);
    await expect(nativeSelection.page('7', 'player', 0, 50, query)).resolves.toEqual(filtered);
    expect(() => parseNativePage(filtered, '7', 'player', 0, 50)).toThrow();
    expect(() => parseNativePage({ ...filtered, records: [first] }, '7', 'player', 0, 50, query)).toThrow();
    expect(() => parseNativePage({ ...filtered, total: 2, records: [...filtered.records, { ...filtered.records[0]!, uid: 6 }] }, '7', 'player', 0, 50, query)).toThrow();
  });

  it('requests bounded public player and staff lists without private or unrelated rows', async () => {
    const query = { ...DEFAULT_NATIVE_QUERY, clubUid: 9001 };
    const common = { identity: { uid: 5, rowId: 1, name: 'Player', clubUid: 9001 },
      calendarAge: 24, primaryNationUid: null, primaryNationName: null, clubName: 'Club',
      weeklyWageGbp: 0, contractExpiresAt: '2015-06-30' };
    const player = { ...common, personKind: 'player', positionSummary: 'ST (C)', marketValueGbp: 0,
      isLoanedIn: false, parentClubUid: null, parentClubName: null, squadNumber: 9 };
    const staff = { ...common, personKind: 'staff', isHuman: false, jobType: 3 };
    for (const [kind, row] of [['player', player], ['staff', staff]] as const) {
      const page = { id: '7', kind, query, total: 1, offset: 0, records: [row] };
      vi.mocked(invoke).mockResolvedValueOnce(page);
      await expect(nativeSelection.people('7', kind, 0, 50, query)).resolves.toEqual(page);
      expect(invoke).toHaveBeenCalledWith('query_native_people', { id: '7', kind, offset: 0, limit: 50, query });
      for (const rejected of [
        { ...page, id: '8' },
        { ...page, records: [{ ...row, private: null }] },
        { ...page, records: [{ ...row, actualCa: 170 }] },
        { ...page, records: [{ ...row, weeklyWageGbp: -1 }] },
        { ...page, records: [{ ...row, identity: { ...row.identity, clubUid: 9002 } }] },
        { ...page, records: [{ ...row, personKind: kind === 'player' ? 'staff' : 'player' }] }
      ]) {
        vi.mocked(invoke).mockResolvedValueOnce(rejected);
        await expect(nativeSelection.people('7', kind, 0, 50, query)).rejects.toThrow();
      }
    }
  });

  it('accepts only role results bound to the selected player, target and shared public catalogue', async () => {
    const roles = analyzeRoles({ attributes: { finishing: 20 } } as PlayerExport);
    const response = { id: '7', uid: 5, target: null, roles };
    vi.mocked(invoke).mockResolvedValueOnce(response);
    await expect(nativeSelection.roles('7', 5)).resolves.toEqual(roles);
    expect(invoke).toHaveBeenCalledWith('query_native_role_fits', { id: '7', uid: 5, target: null });
    const first = roles[0]!;
    for (const rejected of [
      { ...response, id: '8' },
      { ...response, uid: 6 },
      { ...response, target: { roleId: 'poacher', position: 'ST', duty: 'attack' } },
      { ...response, roles: [...roles, first] },
      { ...response, roles: [{ ...first, actualCa: 180 }, ...roles.slice(1)] },
      { ...response, roles: [{ ...first, coverage: 1 }, ...roles.slice(1)] },
      { ...response, roles: [{ ...first, evidence: [{ attribute: 'finishing', value: 20, weight: 99 }] }, ...roles.slice(1)] }
    ]) {
      vi.mocked(invoke).mockResolvedValueOnce(rejected);
      await expect(nativeSelection.roles('7', 5)).rejects.toThrow();
    }
  });

  it('requests a public person detail without a renderer-controlled visibility mode', async () => {
    const staff = { id: '7', mode: 'realism', kind: 'staff', record: { identity: { uid: 5, rowId: 1, name: 'Staff', clubUid: null },
      personTag: 1, firstName: 'Staff', lastName: '', commonName: null, primaryNationName: null, clubName: null,
      birthDate: null, calendarAge: null, teamType: null, primaryNationUid: null, birthCityUid: null, teamUid: null, isHuman: false, contract: null, attributes: null } };
    vi.mocked(invoke).mockResolvedValueOnce(staff);
    await expect(nativeSelection.detail('7', 'staff', 5)).resolves.toEqual(staff);
    expect(invoke).toHaveBeenCalledWith('query_native_detail', { id: '7', kind: 'staff', uid: 5 });
    const editor = { ...staff, mode: 'editor', record: { ...staff.record, private: {
      staffCa: 0, staffPa: -9, homeReputation: 1, currentReputation: 100, worldReputation: 9999
    } } };
    vi.mocked(invoke).mockResolvedValueOnce(editor);
    await expect(nativeSelection.detail('7', 'staff', 5, 'editor')).resolves.toEqual(editor);
    expect(invoke).toHaveBeenCalledWith('query_native_detail', { id: '7', kind: 'staff', uid: 5 });
    for (const invalid of [editor, { ...staff, record: editor.record }]) {
      vi.mocked(invoke).mockResolvedValueOnce(invalid);
      await expect(nativeSelection.detail('7', 'staff', 5)).rejects.toThrow();
    }
    vi.mocked(invoke).mockResolvedValueOnce({ ...staff, mode: 'editor' });
    await expect(nativeSelection.detail('7', 'staff', 5, 'editor')).rejects.toThrow();
    for (const record of [{ ...staff.record, private: null }, { ...staff.record, staffCa: 200 }, { ...staff.record, personTag: 9 }, { ...staff.record, primaryNationName: 'Unknown nation' },
      { ...staff.record, contract: { clubUid: 9, clubName: 'Wrong club', weeklyWageGbp: 0, expiresAt: null, joinedAt: null, isLoan: false, jobType: 1, squadNumber: null } },
      { ...staff.record, attributes: { attacking: 21 } }, { ...staff.record, identity: { ...staff.record.identity, uid: 6 } }]) {
      vi.mocked(invoke).mockResolvedValueOnce({ ...staff, record });
      await expect(nativeSelection.detail('7', 'staff', 5)).rejects.toThrow('Malformed native person detail');
    }
  });

  it('accepts only bounded, source-consistent organization detail responses', async () => {
    const stadium = { id: '7', mode: 'realism', kind: 'stadium', record: {
      identity: { uid: 5, rowId: 1, name: null, clubUid: null },
      nameProvenance: 'not_stored_in_save', capacity: 0, seatingCapacity: 0, expansionCapacity: 150,
      ownerClubUid: null, ownerClubName: null, cityUid: 7, cityName: null, latitude: null, longitude: -180
    } };
    vi.mocked(invoke).mockResolvedValueOnce(stadium);
    await expect(nativeSelection.detail('7', 'stadium', 5)).resolves.toEqual(stadium);
    expect(invoke).toHaveBeenCalledWith('query_native_detail', { id: '7', kind: 'stadium', uid: 5 });
    for (const record of [
      { ...stadium.record, latitude: 91 }, { ...stadium.record, longitude: Infinity },
      { ...stadium.record, nameProvenance: 'decoded_save' }, { ...stadium.record, private: null }
    ]) {
      vi.mocked(invoke).mockResolvedValueOnce({ ...stadium, record });
      await expect(nativeSelection.detail('7', 'stadium', 5)).rejects.toThrow();
    }
    const enriched = { ...stadium, record: { ...stadium.record, identity: { ...stadium.record.identity, name: 'Sân A' }, nameProvenance: 'lang_db', cityName: 'Thành phố A' } };
    vi.mocked(invoke).mockResolvedValueOnce(enriched);
    await expect(nativeSelection.detail('7', 'stadium', 5)).resolves.toEqual(enriched);
    const competition = { id: '7', mode: 'realism', kind: 'competition', record: {
      identity: { uid: 5, rowId: 1, name: 'League', clubUid: null },
      nameProvenance: 'decoded_save', shortName: null, teamCount: 8, sampleClubs: ['Club A', 'Club B']
    } };
    vi.mocked(invoke).mockResolvedValueOnce(competition);
    await expect(nativeSelection.detail('7', 'competition', 5)).resolves.toEqual(competition);
    for (const sampleClubs of [Array.from({ length: 7 }, (_, i) => String(i)), ['Club A', 'Club A']]) {
      vi.mocked(invoke).mockResolvedValueOnce({ ...competition, record: { ...competition.record, sampleClubs } });
      await expect(nativeSelection.detail('7', 'competition', 5)).rejects.toThrow();
    }
  });

  it('localizes every structured native failure without displaying private paths', () => {
    const errors = ['busy', 'cancelled', 'invalid_path', 'source_changed', 'source_mismatch', 'stale_selection',
      'id_exhausted', 'io', 'invalid_query', { decode: 'unsupported_db_version' }, { decode: 'missing_game_db' }, { decode: 'size_limit_exceeded' }, { decode: 'invalid_signature' },
      { decode: 'unsupported_container' }, { decode: 'corrupt_directory' }, { decode: 'corrupt_member' },
      { decode: 'corrupt_database' }, { decode: 'tampered_checksum' }, { decode: 'io' }, 'C:\\private\\career.fm'];
    for (const error of errors) {
      expect(nativeVi).toHaveProperty(nativeSelectionError(error));
    }
    expect(nativeSelectionError('C:\\private\\career.fm')).not.toContain('career.fm');
  });
});
