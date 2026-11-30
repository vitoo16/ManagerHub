import { STADIUM_DRAFT_NUMBER_RANGES, type DecodedSaveStadium, type StadiumDraftPatch,
  type StadiumDraftNumberKey } from '@managerhub/domain/fm2013-offline';
import type { ScalarEditorField } from './EditorScalarFields';

function field(id: StadiumDraftNumberKey, label: string): ScalarEditorField<DecodedSaveStadium, StadiumDraftPatch> {
  const [min, max] = STADIUM_DRAFT_NUMBER_RANGES[id];
  return { id, label, group: 'Stadium Capacities', min, max, step: 500, read: stadium => stadium[id], patch: value => ({ [id]: value }) };
}

export const STADIUM_FIELDS = [
  field('capacity', 'Capacity'), field('seatingCapacity', 'Seating'), field('expansionCapacity', 'Expansion')
] as const;
