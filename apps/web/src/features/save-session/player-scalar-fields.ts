import registry from '@managerhub/domain/fm2013-draft-fields' with { type: 'json' };
import { PLAYER_DRAFT_NUMBER_RANGES, readPlayerDraftNumber, type DecodedSavePlayer,
  type PlayerDraftNumberKey, type PlayerDraftPatch } from '@managerhub/domain/fm2013-offline';
import type { NumericMassField } from './numeric-mass-edit';

type ScalarSection = 'general' | 'profile' | 'contract' | 'positions';
interface PlayerScalarField extends NumericMassField<DecodedSavePlayer, PlayerDraftPatch> {
  readonly id: PlayerDraftNumberKey;
  readonly section: ScalarSection;
  readonly suffix: string;
  readonly min: number;
  readonly max: number;
  readonly step?: number;
  readonly massEditable: boolean;
}

function field(id: PlayerDraftNumberKey, label: string, section: ScalarSection,
  group: string, suffix = '', step?: number): PlayerScalarField {
  const [min, max] = PLAYER_DRAFT_NUMBER_RANGES[id];
  const spec = registry.player[id];
  return {
    id, label, section, group, suffix, min, max, step, massEditable: !('mass' in spec && spec.mass === false),
    read: player => readPlayerDraftNumber(player, id),
    patch: value => ({ [id]: value })
  };
}

export const PLAYER_SCALAR_FIELDS: readonly PlayerScalarField[] = [
  field('actualCa', 'Actual CA', 'general', 'Ability', ' (1–200)'),
  field('potentialAbility', 'Actual PA', 'general', 'Ability', ' (1–200)'),
  field('morale', 'Morale', 'general', 'Ability', ' (1–20)'),
  field('marketValueGbp', 'Market value (£)', 'general', 'Active Contract', '', 50_000),
  field('homeReputation', 'Home reputation', 'general', 'Ability'),
  field('currentReputation', 'Current reputation', 'general', 'Ability'),
  field('worldReputation', 'World reputation', 'general', 'Ability'),
  field('heightCm', 'Height (cm)', 'profile', 'Profile'),
  field('weightKg', 'Weight (kg)', 'profile', 'Profile'),
  field('intCaps', 'International caps', 'profile', 'Profile'),
  field('intGoals', 'International goals', 'profile', 'Profile'),
  field('weeklyWageGbp', 'Weekly wage (£)', 'contract', 'Active Contract', '', 1_000),
  field('squadNumber', 'Squad number', 'contract', 'Active Contract', ' (1–99)'),
  field('leftFoot', 'Left foot', 'positions', 'Positions & Feet'),
  field('rightFoot', 'Right foot', 'positions', 'Positions & Feet')
];
