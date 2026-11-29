import { beforeAll, describe, expect, it } from 'vitest';
import { applyDraftOverlayToDatabase, buildClubSquadPresetOverlay, buildMassEditClubsOverlay,
  CLUB_DRAFT_NUMBER_RANGES, commitEditorTransaction, createEmptyEditorState, decodeFm2013Save,
  EMPTY_SAVE_DRAFT_OVERLAY, redoEditorTransaction, undoEditorTransaction, validateClubDraftPatch,
  type DecodedSaveDatabase } from '@managerhub/domain/fm2013-offline';
import { buildSyntheticFm2013Save } from '@managerhub/domain/fm2013-synthetic';
import { CLUB_SCALAR_FIELDS } from './club-scalar-fields';
import { CLUB_MASS_FIELDS } from './numeric-mass-fields';

let db: DecodedSaveDatabase;
beforeAll(async () => { db = await decodeFm2013Save(await buildSyntheticFm2013Save(), { fileName: 'club.fm' }); });

describe('club draft registry', () => {
  it('keeps individual and mass fields tied to validated ranges', () => {
    expect(CLUB_SCALAR_FIELDS.map(field => field.id).sort()).toEqual(Object.keys(CLUB_DRAFT_NUMBER_RANGES).sort());
    expect(CLUB_MASS_FIELDS).toBe(CLUB_SCALAR_FIELDS);
    for (const field of CLUB_SCALAR_FIELDS) {
      expect(() => validateClubDraftPatch(field.patch(field.min))).not.toThrow();
      expect(() => validateClubDraftPatch(field.patch(field.max))).not.toThrow();
      expect(() => validateClubDraftPatch(field.patch(field.max + 1))).toThrow();
    }
  });

  it('skips missing finance and facility values in presets and rejects direct edits', () => {
    const club = db.clubs[0]!;
    const unknown = { ...club, financeType: 'basic' as const, balanceGbp: null, trainingFacilities: null, yearFounded: null };
    for (const key of ['balanceGbp', 'transferBudgetGbp', 'transferBudgetSeasonGbp', 'weeklyWageBudgetGbp', 'trainingFacilities', 'yearFounded'] as const) {
      const field = CLUB_SCALAR_FIELDS.find(item => item.id === key)!;
      expect(field.read(unknown)).toBeNull();
      expect(() => validateClubDraftPatch(field.patch(field.min), unknown)).toThrow();
    }
    const source = { ...db, clubs: [unknown] };
    const overlay = buildClubSquadPresetOverlay(source, EMPTY_SAVE_DRAFT_OVERLAY, club.uid, 'boost_finances_facilities');
    expect(overlay.clubs[club.uid]).not.toHaveProperty('balanceGbp');
    expect(overlay.clubs[club.uid]).not.toHaveProperty('trainingFacilities');
    expect(overlay.clubs[club.uid]).not.toHaveProperty('transferBudgetGbp');
    expect(() => validateClubDraftPatch(overlay.clubs[club.uid]!, unknown)).not.toThrow();
  });

  it('keeps season budget and founding year scoped to a reversible club-only draft', () => {
    const club = db.clubs[0]!;
    const state = createEmptyEditorState(db.source.saveId);
    const operation = (overlay: typeof state.present) => buildMassEditClubsOverlay(overlay, [club.uid], {
      transferBudgetSeasonGbp: 90_000_000, yearFounded: 1901
    });
    expect(() => commitEditorTransaction(state, db, 'realism', 'Club', operation)).toThrow();
    const changed = commitEditorTransaction(state, db, 'editor', 'Club', operation);
    const working = applyDraftOverlayToDatabase(db, changed.present);
    expect(working.clubs[0]).toEqual({ ...club, transferBudgetSeasonGbp: 90_000_000, yearFounded: 1901 });
    expect(working.players).toBe(db.players);
    expect(working.staff).toBe(db.staff);
    expect(redoEditorTransaction(undoEditorTransaction(changed)).present).toEqual(changed.present);
  });
});
