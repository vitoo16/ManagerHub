import { beforeAll, describe, expect, it } from 'vitest';
import {
  applyDraftOverlayToDatabase, buildClubSquadPresetOverlay, buildMassEditPlayersOverlay,
  buildPlayerPresetPatch, commitEditorTransaction, createEmptyEditorState, decodeFm2013Save,
  EMPTY_SAVE_DRAFT_OVERLAY, PLAYER_DRAFT_NUMBER_RANGES, redoEditorTransaction, undoEditorTransaction,
  summarizeDraftChanges, validatePlayerDraftPatch,
  type DecodedSaveDatabase, type DecodedSavePlayer
} from '@managerhub/domain/fm2013-offline';
import { buildSyntheticFm2013Save } from '@managerhub/domain/fm2013-synthetic';
import { PLAYER_MASS_FIELDS } from './numeric-mass-fields';
import { planNumericMassEdit } from './numeric-mass-edit';
import { PLAYER_SCALAR_FIELDS } from './player-scalar-fields';

let database: DecodedSaveDatabase;
let player: DecodedSavePlayer;

beforeAll(async () => {
  database = await decodeFm2013Save(await buildSyntheticFm2013Save(), { fileName: 'player-editor.fm' });
  player = database.players.find(p => p.uid === 10011)!;
});

describe('player draft fields', () => {
  it('shares all scalar field identities and validation bounds with single and mass editing', () => {
    expect(PLAYER_SCALAR_FIELDS.map(field => field.id).sort()).toEqual(Object.keys(PLAYER_DRAFT_NUMBER_RANGES).sort());
    expect(new Set(PLAYER_MASS_FIELDS.map(field => field.id)).size).toBe(PLAYER_MASS_FIELDS.length);
    for (const field of PLAYER_SCALAR_FIELDS) {
      const [min, max] = PLAYER_DRAFT_NUMBER_RANGES[field.id];
      expect([field.min, field.max]).toEqual([min, max]);
      expect(() => validatePlayerDraftPatch(field.patch(min))).not.toThrow();
      expect(() => validatePlayerDraftPatch(field.patch(max))).not.toThrow();
      for (const invalid of [min - 1, max + 1, min + 0.5]) {
        expect(() => validatePlayerDraftPatch(field.patch(invalid))).toThrow();
      }
      expect(PLAYER_MASS_FIELDS.includes(field)).toBe(field.massEditable);
    }
  });

  it('rejects unknown fields instead of fabricating values and skips unavailable mass targets', () => {
    const unknown = { ...player, uid: 2, heightCm: null, weightKg: null, morale: null, marketValueGbp: null, contract: null };
    for (const id of ['heightCm', 'weightKg', 'morale', 'marketValueGbp', 'weeklyWageGbp', 'squadNumber'] as const) {
      const field = PLAYER_SCALAR_FIELDS.find(item => item.id === id)!;
      expect(field.read(unknown)).toBeNull();
      expect(() => validatePlayerDraftPatch(field.patch(field.min), unknown)).toThrow();
    }
    expect(() => validatePlayerDraftPatch({ contractExpiresAt: '2020-06-30' }, unknown)).toThrow();
    const field = PLAYER_MASS_FIELDS.find(item => item.id === 'heightCm')!;
    const planned = planNumericMassEdit([player, unknown], field, { query: '', all: true, raw: '200' },
      item => item.displayName, validatePlayerDraftPatch);
    expect(planned.unavailable).toBe(1);
    expect(planned.changes.map(change => change.record.uid)).toEqual([player.uid]);
  });

  it('edits only observed profile and reputation fields as one reversible Editor transaction', () => {
    const initial = createEmptyEditorState(database.source.saveId);
    const patch = { homeReputation: 7000, heightCm: 200, weightKg: 100 };
    const operation = (current: typeof initial.present) => buildMassEditPlayersOverlay(current, [player.uid], patch);
    expect(() => commitEditorTransaction(initial, database, 'realism', 'Profile', operation)).toThrow();
    const updated = commitEditorTransaction(initial, database, 'editor', 'Profile', operation);
    const edited = applyDraftOverlayToDatabase(database, updated.present).players.find(p => p.uid === player.uid)!;
    expect(edited).toEqual({ ...player, ...patch });
    expect(summarizeDraftChanges(database, updated.present).map(change => change.field).sort()).toEqual(Object.keys(patch).sort());
    const undone = undoEditorTransaction(updated);
    expect(undone.present).toEqual(initial.present);
    expect(redoEditorTransaction(undone).present).toEqual(updated.present);
  });

  it('generates valid presets without inventing morale, PA, goalkeeper ratings or dates', () => {
    const unknownPa = { ...player, potentialAbility: -9, morale: null, positions: { ...player.positions, GK: 0 } };
    expect(buildPlayerPresetPatch(unknownPa, 'match_ca_to_pa')).toEqual({});
    expect(buildPlayerPresetPatch(unknownPa, 'wonderkid_pa_200')).toEqual({});
    expect(PLAYER_SCALAR_FIELDS.find(field => field.id === 'potentialAbility')?.read(unknownPa)).toBeNull();
    expect(() => validatePlayerDraftPatch({ potentialAbility: 200 }, unknownPa)).toThrow('not available');
    expect(buildPlayerPresetPatch(unknownPa, 'inspire_morale')).not.toHaveProperty('morale');
    const positions = buildPlayerPresetPatch(unknownPa, 'natural_all_positions');
    expect(positions.positions).not.toHaveProperty('GK');
    expect(() => validatePlayerDraftPatch(positions, unknownPa)).not.toThrow();
    expect(buildPlayerPresetPatch({ ...player, contract: null }, 'extend_contract_5y')).toEqual({});
    const contracted = { ...player, contract: { ...player.contract!, expiresAt: '2024-02-29' } };
    expect(buildPlayerPresetPatch(contracted, 'extend_contract_5y', '2020-01-01')).toEqual({ contractExpiresAt: '2029-02-28' });
    expect(buildPlayerPresetPatch(contracted, 'extend_contract_5y', '2026-01-01')).toEqual({ contractExpiresAt: '2031-01-01' });
    expect(buildPlayerPresetPatch({ ...contracted, contract: { ...contracted.contract, expiresAt: null } }, 'extend_contract_5y')).toEqual({});
  });

  it('does not apply squad presets to missing PA or morale', () => {
    const unknown = { ...player, potentialAbility: -9, morale: null };
    const source = { ...database, players: [unknown] };
    for (const preset of ['inspire_team', 'match_squad_ca_pa'] as const) {
      expect(buildClubSquadPresetOverlay(source, EMPTY_SAVE_DRAFT_OVERLAY, player.clubUid!, preset).players).toEqual({});
    }
  });
});
