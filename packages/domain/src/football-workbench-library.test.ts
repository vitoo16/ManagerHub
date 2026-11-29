import { describe, expect, it } from 'vitest';
import { ATTRIBUTE_LABELS, type PlayerDataset, type PlayerExport } from './player-import';
import { FORMATIONS, optimizeSquad } from './squad-optimizer';
import { createDefaultSquadPlans } from './squad-scenarios';
import { bindFootballWorkbench, decodeFootballWorkbench, encodeFootballWorkbench, footballWorkbenchStorageKey,
  makeWorkbenchRecord, MAX_WORKBENCH_RECORDS, restoreWorkbenchRecord } from './football-workbench-library';
import type { MatchReviewInput } from './match-review';

const plan = createDefaultSquadPlans().A;
const attributes = Object.fromEntries(Object.keys(ATTRIBUTE_LABELS).map(key => [key, 15]));
const roster: PlayerExport[] = FORMATIONS[plan.formation].map((slot, index) => ({
  id: slot.id, name: 'Fixture ' + slot.id, nativeId: index + 1, age: 24, position: slot.position,
  nationality: null, club: 'Fixture FC', attributes, source: 'decoded_save', verification: 'verified',
  birthDate: '1988-01-01', weeklyWageGbp: 500, contractExpiresAt: '2018-06-30'
}));
const dataset: PlayerDataset = { source: 'decoded_save', fileName: 'Fixture.fm', importedAt: '2013-02-28',
  players: roster, warnings: [], attributeColumns: ['leadership', 'teamwork'], actualCaAvailable: false, potentialAbilityAvailable: false,
  saveId: 'a'.repeat(64), clubFilterUid: 111, saveEdition: 'FM2013', saveBuild: '13.3.3f359652', saveGameDate: '2013-02-28' };
const now = '2026-11-30T00:00:00.000Z';
const review: MatchReviewInput = { opponent: ' Harbor ', matchDate: '2013-03-01', goalsFor: 2, goalsAgainst: 1,
  shotsFor: null, shotsAgainst: null, possession: null, intention: 'Press', observation: 'Spacing', nextAdjustment: 'Review' };
const bind = (source = dataset, config = plan, active: 'A' | 'B' = 'A') =>
  bindFootballWorkbench(source, config, active, optimizeSquad(source.players, config.formation, config));

describe('source-bound football workbench', () => {
  it('separates library identity from visible revision and plan', async () => {
    const original = await bind();
    const repeated = await bind({ ...dataset, importedAt: 'later' });
    expect(repeated.scope).toBe(original.scope);
    expect(repeated.revision).toBe(original.revision);
    const next = await bind(dataset, { ...plan, lockedSlots: { gk: 'gk' } });
    expect(next.scope).toBe(original.scope);
    expect(next.revision).not.toBe(original.revision);
    expect((await bind(dataset, plan, 'B')).scope).not.toBe(original.scope);
    expect((await bind({ ...dataset, clubFilterUid: 112 })).scope).not.toBe(original.scope);
    expect((await bind({ ...dataset, saveId: 'b'.repeat(64) })).scope).not.toBe(original.scope);
  });
  it('does not bind to Editor-only abilities or hidden source fields', async () => {
    const original = await bind();
    const editor = await bind({ ...dataset, saveMode: 'editor', actualCaAvailable: true, potentialAbilityAvailable: true,
      players: roster.map(player => ({ ...player, actualCa: 150, potentialAbility: 180, currentReputation: 9000 })) });
    expect(editor.scope).toBe(original.scope);
    expect(editor.revision).toBe(original.revision);
    const revised = await bind({ ...dataset, players: roster.map(player => player.id === 'gk' ? { ...player, weeklyWageGbp: 1000 } : player) });
    expect(revised.scope).toBe(original.scope);
    expect(revised.revision).not.toBe(original.revision);
  });
  it('requires a valid source and complete XI', async () => {
    await expect(bind({ ...dataset, clubFilterUid: null })).rejects.toThrow();
    await expect(bind({ ...dataset, saveId: 'fake' })).rejects.toThrow();
    await expect(bind({ ...dataset, players: roster.slice(1) })).rejects.toThrow();
    await expect(bind({ ...dataset, source: 'game_export', actualCaAvailable: true })).rejects.toThrow();
  });
  it('roundtrips each assumption without storing source data or metrics', async () => {
    const binding = await bind();
    const contingency = makeWorkbenchRecord('contingency', binding, { absentIds: ['gk'], strategy: 'reorganize' }, 'absence', now);
    const leadership = makeWorkbenchRecord('leadership', binding, { captainId: 'gk', viceId: 'lb' }, 'leaders', now);
    const training = makeWorkbenchRecord('training', binding, 17, 'training', now);
    const continuity = makeWorkbenchRecord('continuity', binding, { years: 5, maxAge: 35, maximumWeeklyWageGbp: null, minimumAverageFit: 65 }, 'continuity', now);
    const observation = makeWorkbenchRecord('review', binding, review, 'review', now);
    for (const raw of [
      encodeFootballWorkbench([contingency], 'contingency', binding),
      encodeFootballWorkbench([leadership], 'leadership', binding),
      encodeFootballWorkbench([training], 'training', binding),
      encodeFootballWorkbench([continuity], 'continuity', binding),
      encodeFootballWorkbench([observation], 'review', binding)
    ]) expect(raw).not.toMatch(/Fixture|attributes|actualCa|potentialAbility|weeklyWageGbp|nativeId/);
    expect(decodeFootballWorkbench(encodeFootballWorkbench([contingency], 'contingency', binding), 'contingency', binding)).toEqual([contingency]);
    expect(restoreWorkbenchRecord(leadership, 'leadership', binding)).toEqual(leadership.value);
    expect(restoreWorkbenchRecord(training, 'training', binding)).toBe(17);
    expect(restoreWorkbenchRecord(continuity, 'continuity', binding)).toEqual(continuity.value);
    expect(restoreWorkbenchRecord(observation, 'review', binding)).toEqual({ ...review, opponent: 'Harbor' });
  });
  it('keeps older revisions listable and removable, never restorable against a new XI/constraint', async () => {
    const binding = await bind();
    const prior = makeWorkbenchRecord('contingency', binding, { absentIds: ['gk'], strategy: 'preserve-slots' }, 'old', now);
    const changed = await bind(dataset, { ...plan, lockedSlots: { gk: 'gk' } });
    const raw = encodeFootballWorkbench([prior], 'contingency', binding);
    expect(footballWorkbenchStorageKey(changed, 'contingency')).toBe(footballWorkbenchStorageKey(binding, 'contingency'));
    const records = decodeFootballWorkbench(raw, 'contingency', changed);
    expect(records).toEqual([prior]);
    expect(() => restoreWorkbenchRecord(records[0]!, 'contingency', changed)).toThrow('stale_workbench_record');
    expect(decodeFootballWorkbench(encodeFootballWorkbench([], 'contingency', changed), 'contingency', changed)).toEqual([]);
  });
  it('supports multiple match review observations in the same scope without overwriting earlier inputs', async () => {
    const binding = await bind();
    const first = makeWorkbenchRecord('review', binding, review, 'first', now);
    const second = makeWorkbenchRecord('review', binding, { ...review, matchDate: '2013-03-08', goalsFor: null, goalsAgainst: null }, 'second', now);
    const result = decodeFootballWorkbench(encodeFootballWorkbench([second, first], 'review', binding), 'review', binding);
    expect(result.map(row => row.value.matchDate)).toEqual(['2013-03-08', '2013-03-01']);
    expect(result[0]?.value.goalsFor).toBeNull();
  });
  it('rejects invalid assumptions and unexpected hidden keys', async () => {
    const binding = await bind();
    expect(() => makeWorkbenchRecord('contingency', binding, { absentIds: ['alien'], strategy: 'reorganize' }, 'x', now)).toThrow();
    expect(() => makeWorkbenchRecord('contingency', binding, { absentIds: ['gk','gk'], strategy: 'reorganize' }, 'x', now)).toThrow();
    expect(() => makeWorkbenchRecord('leadership', binding, { captainId: 'gk', viceId: 'gk' }, 'x', now)).toThrow();
    expect(() => makeWorkbenchRecord('training', binding, 21, 'x', now)).toThrow();
    expect(() => makeWorkbenchRecord('continuity', binding, { years: 5, maxAge: 99, maximumWeeklyWageGbp: null, minimumAverageFit: 60 }, 'x', now)).toThrow();
    expect(() => makeWorkbenchRecord('review', binding, { ...review, goalsAgainst: null }, 'x', now)).toThrow();
    const injected = { ...review, actualCa: 150 };
    expect(() => makeWorkbenchRecord('review', binding, injected, 'x', now)).toThrow();
    expect(() => makeWorkbenchRecord('training', binding, 15, 'x', 'not-a-date')).toThrow();
  });
  it('rejects corrupted, over-capacity, duplicate and cross-kind or cross-source data atomically', async () => {
    const binding = await bind();
    const record = makeWorkbenchRecord('training', binding, 15, 'valid', now);
    const raw = encodeFootballWorkbench([record], 'training', binding);
    expect(decodeFootballWorkbench(null, 'training', binding)).toEqual([]);
    expect(() => decodeFootballWorkbench('{invalid', 'training', binding)).toThrow();
    expect(() => decodeFootballWorkbench('x'.repeat(96_001), 'training', binding)).toThrow();
    expect(() => decodeFootballWorkbench(raw, 'review', binding)).toThrow();
    expect(() => decodeFootballWorkbench(raw, 'training', { ...binding, scope: 'b'.repeat(64) })).toThrow();
    expect(() => encodeFootballWorkbench([record, record], 'training', binding)).toThrow();
    expect(() => encodeFootballWorkbench(Array.from({ length: MAX_WORKBENCH_RECORDS + 1 }, (_, i) => ({ ...record, id: 'record-' + i })), 'training', binding)).toThrow();
  });
});
