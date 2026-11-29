import { STAFF_DRAFT_NUMBER_RANGES, readStaffDraftNumber, type DecodedSaveStaff,
  type StaffDraftNumberKey, type StaffDraftPatch } from '@managerhub/domain/fm2013-offline';
import type { ScalarEditorField } from './EditorScalarFields';

interface StaffScalarField extends ScalarEditorField<DecodedSaveStaff, StaffDraftPatch> {
  readonly id: StaffDraftNumberKey;
  readonly section: 'general' | 'contract';
}
function field(id: StaffDraftNumberKey, label: string, section: StaffScalarField['section'] = 'general',
  suffix?: string, step?: number): StaffScalarField {
  const [min, max] = STAFF_DRAFT_NUMBER_RANGES[id];
  return { id, label, section, group: section === 'contract' ? 'Active Contract' : 'Ability',
    min, max, suffix, step, read: staff => readStaffDraftNumber(staff, id), patch: value => ({ [id]: value }) };
}

export const STAFF_SCALAR_FIELDS: readonly StaffScalarField[] = [
  field('staffCa', 'Staff CA', 'general', ' (1–200)'),
  field('staffPa', 'Staff PA', 'general', ' (1–200)'),
  field('homeReputation', 'Home reputation'),
  field('currentReputation', 'Current reputation'),
  field('worldReputation', 'World reputation'),
  field('weeklyWageGbp', 'Weekly wage (£)', 'contract', '', 500)
];
