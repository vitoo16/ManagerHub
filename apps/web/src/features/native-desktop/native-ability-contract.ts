import model from '@managerhub/domain/rca-model' with { type: 'json' };
import type { AbilityBudgetViewData, RcaDisclosure } from '../AbilityBudgetView';
import { exactKeys, integer, record, selectionId, signedId } from './native-contract';

export interface NativeAbilitySnapshot extends AbilityBudgetViewData {
  readonly ca: number | null;
  readonly pa: number | null;
  readonly rcaDiagnostics: RcaDisclosure;
}
export interface NativeAbilityBudget {
  readonly id: string;
  readonly uid: number;
  readonly previewToken: string | null;
  readonly source: NativeAbilitySnapshot;
  readonly draft: NativeAbilitySnapshot | null;
  readonly proposed: NativeAbilitySnapshot | null;
}

const profile = model.profiles.FM2013;
const nullableRating = (value: unknown, max: number): value is number | null => value === null || integer(value, 1, max);
const difference = (a: number | null, b: number | null) => a === null || b === null ? null : a - b;

export function validDisclosure(value: unknown, target?: string): value is RcaDisclosure {
  if (!record(value) || !exactKeys(value, ['status', 'profile', 'selectedPosition', 'positionSelectionBasis', 'observedWeightCoverage', 'candidateScores', 'foot']) ||
      !record(value.profile) || !exactKeys(value.profile, ['profileId', 'edition']) || value.profile.profileId !== profile.profileId || value.profile.edition !== profile.edition ||
      typeof value.observedWeightCoverage !== 'number' || !Number.isFinite(value.observedWeightCoverage) || value.observedWeightCoverage < 0 || value.observedWeightCoverage > 1 ||
      !Array.isArray(value.candidateScores)) return false;
  const basis = value.positionSelectionBasis;
  const knownBasis = target ? basis === 'explicit-override' : basis === 'natural-20' || basis === 'highest-familiarity' || basis === 'default-mc';
  if (value.status === 'evaluated') {
    if (!knownBasis || value.observedWeightCoverage < 0.7 || typeof value.selectedPosition !== 'string' ||
        !profile.positionsSupported.includes(value.selectedPosition) || (target !== undefined && value.selectedPosition !== target) || value.candidateScores.length !== 1 ||
        !record(value.candidateScores[0]) || !exactKeys(value.candidateScores[0], ['isFallbackMapping']) ||
        value.candidateScores[0].isFallbackMapping !== Object.hasOwn(profile.positionFallbackNotes, value.selectedPosition) ||
        !record(value.foot) || !exactKeys(value.foot, ['weakerFootRating', 'weakerFootWeight']) || !nullableRating(value.foot.weakerFootRating, 20)) return false;
    const archetype = profile.positionArchetypeMap[value.selectedPosition as keyof typeof profile.positionArchetypeMap] as keyof typeof model.archetypes;
    return value.foot.weakerFootWeight === model.archetypes[archetype].weakerFootWeight;
  }
  if (value.selectedPosition !== null || value.candidateScores.length !== 0 || value.foot !== null) return false;
  if (value.status === 'insufficient-attributes') return knownBasis && value.observedWeightCoverage < 0.7;
  return (value.status === 'unknown-build' || value.status === 'unsupported-build' || value.status === 'unsupported-position') &&
    basis === 'none' && value.observedWeightCoverage === 0;
}

export function validSnapshot(value: unknown): value is NativeAbilitySnapshot {
  if (!record(value) || !exactKeys(value, ['ca', 'pa', 'remainingPotential', 'recommendedCa', 'remainingRcaBudget', 'autoMatchAvailable', 'advisoryRca',
    'caMinusAdvisoryRca', 'paMinusAdvisoryRca', 'exceedsPotentialAbility', 'rcaDiagnostics']) ||
      !nullableRating(value.ca, 200) || !nullableRating(value.pa, 200) || !nullableRating(value.advisoryRca, 200) ||
      value.recommendedCa !== null || value.remainingRcaBudget !== null || value.autoMatchAvailable !== false || !validDisclosure(value.rcaDiagnostics)) return false;
  return (value.rcaDiagnostics.status === 'evaluated') === (value.advisoryRca !== null) &&
    value.remainingPotential === difference(value.pa, value.ca) &&
    value.caMinusAdvisoryRca === difference(value.ca, value.advisoryRca) &&
    value.paMinusAdvisoryRca === difference(value.pa, value.advisoryRca) &&
    value.exceedsPotentialAbility === (value.advisoryRca !== null && value.pa !== null && value.advisoryRca > value.pa);
}

/** No renderer-supplied player facts, model override, or write-capable result. */
export function parseNativeAbilityBudget(value: unknown, id: string, uid: number, previewToken: string | null): NativeAbilityBudget {
  if (!record(value) || !exactKeys(value, ['id', 'uid', 'previewToken', 'source', 'draft', 'proposed']) ||
      !selectionId(id) || value.id !== id || !signedId(uid) || value.uid !== uid ||
      (previewToken !== null && !selectionId(previewToken)) || value.previewToken !== previewToken ||
      !validSnapshot(value.source) || (value.draft !== null && !validSnapshot(value.draft)) ||
      (value.proposed !== null && (previewToken === null || !validSnapshot(value.proposed)))) {
    throw new Error('Malformed native ability budget');
  }
  return value as unknown as NativeAbilityBudget;
}
