import { beforeAll, describe, expect, it } from 'vitest';
import { applyDraftOverlayToDatabase, commitEditorTransaction, createEmptyEditorState, decodeFm2013Save,
  redoEditorTransaction, STADIUM_DRAFT_NUMBER_RANGES, undoEditorTransaction, validateStadiumDraftPatch,
  type DecodedSaveDatabase, type StadiumDraftPatch } from '@managerhub/domain/fm2013-offline';
import { buildSyntheticFm2013Save } from '@managerhub/domain/fm2013-synthetic';
import { STADIUM_FIELDS } from './stadium-scalar-fields';

let db: DecodedSaveDatabase;
beforeAll(async () => { db = await decodeFm2013Save(await buildSyntheticFm2013Save(), { fileName: 'stadium.fm' }); });

describe('stadium drafts', () => {
  it('shares editor bounds with domain validators', () => {
    expect(STADIUM_FIELDS.map(field => field.id).sort()).toEqual(Object.keys(STADIUM_DRAFT_NUMBER_RANGES).sort());
    for (const field of STADIUM_FIELDS) {
      expect(() => validateStadiumDraftPatch(field.patch(field.min))).not.toThrow();
      expect(() => validateStadiumDraftPatch(field.patch(field.max))).not.toThrow();
      expect(() => validateStadiumDraftPatch(field.patch(field.max + 1))).toThrow();
    }
  });

  it('enforces seating constraints, preserves external name provenance and reverses scoped edits', () => {
    const stadium = db.stadiums[0]!;
    const source = { ...db, stadiums: [{ ...stadium, customName: 'External name', nameProvenance: 'lang_db' as const }] };
    const state = createEmptyEditorState(source.source.saveId);
    const operation = (patch: StadiumDraftPatch) => (overlay: typeof state.present) => ({
      ...overlay, stadiums: { ...overlay.stadiums, [stadium.uid]: patch }
    });
    expect(() => commitEditorTransaction(state, source, 'editor', 'Invalid seating', operation({ capacity: 100, seatingCapacity: 101 }))).toThrow();
    expect(() => commitEditorTransaction(state, source, 'realism', 'Capacity', operation({ capacity: 100000 }))).toThrow();
    const changed = commitEditorTransaction(state, source, 'editor', 'Capacity', operation({ capacity: 100000, seatingCapacity: 90000 }));
    const working = applyDraftOverlayToDatabase(source, changed.present);
    expect(working.stadiums[0]).toEqual({ ...source.stadiums[0], capacity: 100000, seatingCapacity: 90000 });
    expect(working.clubs).toBe(source.clubs);
    expect(redoEditorTransaction(undoEditorTransaction(changed)).present).toEqual(changed.present);
  });
});
