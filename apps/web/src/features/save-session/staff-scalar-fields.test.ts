import { beforeAll, describe, expect, it } from 'vitest';
import { applyDraftOverlayToDatabase, buildMassEditStaffOverlay, commitEditorTransaction, createEmptyEditorState,
  decodeFm2013Save, redoEditorTransaction, STAFF_DRAFT_NUMBER_RANGES, undoEditorTransaction, validateStaffDraftPatch,
  type DecodedSaveDatabase } from '@managerhub/domain/fm2013-offline';
import { buildSyntheticFm2013Save } from '@managerhub/domain/fm2013-synthetic';
import { evaluateFm2013StaffCoaching } from '@managerhub/domain';
import { STAFF_MASS_FIELDS } from './numeric-mass-fields';
import { STAFF_SCALAR_FIELDS } from './staff-scalar-fields';
import { STAFF_ATTR_KEYS } from './staff-attribute-fields';

let db: DecodedSaveDatabase;
beforeAll(async () => { db = await decodeFm2013Save(await buildSyntheticFm2013Save(), { fileName: 'staff.fm' }); });

describe('staff draft registry', () => {
  it('uses shared bounds and all decoded staff attributes in the single and mass editors', () => {
    expect(STAFF_SCALAR_FIELDS.map(field => field.id).sort()).toEqual(Object.keys(STAFF_DRAFT_NUMBER_RANGES).sort());
    const coach = db.staff.find(staff => staff.uid === 50001)!;
    expect(STAFF_ATTR_KEYS.map(field => field.key).sort()).toEqual(Object.keys(coach.attributes!).sort());
    for (const field of STAFF_SCALAR_FIELDS) {
      expect(STAFF_MASS_FIELDS.includes(field)).toBe(true);
      expect(() => validateStaffDraftPatch(field.patch(field.min))).not.toThrow();
      expect(() => validateStaffDraftPatch(field.patch(field.max))).not.toThrow();
      expect(() => validateStaffDraftPatch(field.patch(field.max + 1))).toThrow();
    }
  });

  it('protects nonconcrete PA, absent contracts and absent attribute records', () => {
    const coach = db.staff.find(staff => staff.uid === 50001)!;
    const unknown = { ...coach, staffPa: -9, weeklyWageGbp: null, contractExpiresAt: null, attributes: null };
    for (const key of ['staffPa', 'weeklyWageGbp'] as const) {
      const field = STAFF_SCALAR_FIELDS.find(item => item.id === key)!;
      expect(field.read(unknown)).toBeNull();
      expect(() => validateStaffDraftPatch(field.patch(field.min), unknown)).toThrow();
    }
    expect(() => validateStaffDraftPatch({ contractExpiresAt: '2019-06-30' }, unknown)).toThrow();
    expect(() => validateStaffDraftPatch({ attributes: { attacking: 20 } }, unknown)).toThrow();
  });

  it('updates coaching estimates from a scoped, reversible staff-only draft', () => {
    const coach = db.staff.find(staff => staff.uid === 50001)!;
    const state = createEmptyEditorState(db.source.saveId);
    const operation = (overlay: typeof state.present) => buildMassEditStaffOverlay(overlay, [coach.uid], {
      homeReputation: 8000, worldReputation: 9000, contractExpiresAt: '2019-06-30', attributes: { determination: 20 }
    });
    expect(() => commitEditorTransaction(state, db, 'realism', 'Staff', operation)).toThrow();
    const changed = commitEditorTransaction(state, db, 'editor', 'Staff', operation);
    const working = applyDraftOverlayToDatabase(db, changed.present);
    const edited = working.staff.find(staff => staff.uid === coach.uid)!;
    expect(edited).toMatchObject({ homeReputation: 8000, worldReputation: 9000, contractExpiresAt: '2019-06-30' });
    expect(edited.staffCa).toBe(coach.staffCa);
    expect(edited.staffPa).toBe(coach.staffPa);
    expect(working.players).toBe(db.players);
    expect(evaluateFm2013StaffCoaching(edited.attributes)?.ddm).toBe(evaluateFm2013StaffCoaching(coach.attributes)!.ddm + 20 - coach.attributes!.determination);
    expect(redoEditorTransaction(undoEditorTransaction(changed)).present).toEqual(changed.present);
  });
});
