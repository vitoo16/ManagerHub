import { CLUB_DRAFT_NUMBER_RANGES, readClubDraftNumber, type DecodedSaveClub,
  type ClubDraftNumberKey, type ClubDraftPatch } from '@managerhub/domain/fm2013-offline';
import type { ScalarEditorField } from './EditorScalarFields';

interface ClubScalarField extends ScalarEditorField<DecodedSaveClub, ClubDraftPatch> {
  readonly id: ClubDraftNumberKey;
  readonly section: 'general' | 'profile' | 'facilities';
}
function field(id: ClubDraftNumberKey, label: string, section: ClubScalarField['section'],
  group: string, suffix?: string, step?: number): ClubScalarField {
  const [min, max] = CLUB_DRAFT_NUMBER_RANGES[id];
  return { id, label, section, group, min, max, suffix, step, read: club => readClubDraftNumber(club, id), patch: value => ({ [id]: value }) };
}

export const CLUB_SCALAR_FIELDS: readonly ClubScalarField[] = [
  field('balanceGbp', 'Balance (£)', 'general', 'Finances', '', 250_000),
  field('transferBudgetGbp', 'Transfer budget (£)', 'general', 'Finances', '', 250_000),
  field('transferBudgetSeasonGbp', 'Season transfer budget (£)', 'general', 'Finances', '', 250_000),
  field('weeklyWageBudgetGbp', 'Wage budget (£)', 'general', 'Finances', '', 10_000),
  field('trainingFacilities', 'Training facilities', 'facilities', 'Facilities', ' (1–20)'),
  field('youthFacilities', 'Youth facilities', 'facilities', 'Facilities', ' (1–20)'),
  field('youthCoaching', 'Youth coaching', 'facilities', 'Facilities', ' (1–20)'),
  field('youthRecruitment', 'Youth recruitment', 'facilities', 'Facilities', ' (1–20)'),
  field('yearFounded', 'Founded', 'profile', 'Profile')
];
