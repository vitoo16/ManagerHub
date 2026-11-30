import type { AttributeKey } from './player-import';
import type { RcaArchetypeId, RcaArchetypeWeightSpec, RcaZeroCostHiddenTrait, RcaZeroCostPersonalityTrait } from './rca-types';
import model from './rca-model.json' with { type: 'json' };

export const ZERO_COST_VISIBLE_ATTRIBUTES = model.zeroCostVisibleAttributes as readonly AttributeKey[];
export const ZERO_COST_HIDDEN_TRAITS = model.zeroCostHiddenTraits as readonly RcaZeroCostHiddenTrait[];
export const ZERO_COST_PERSONALITY_TRAITS = model.zeroCostPersonalityTraits as readonly RcaZeroCostPersonalityTrait[];
export const ATTRIBUTE_GROUP_BY_KEY = model.attributeGroups as Readonly<Record<AttributeKey, 'Technical' | 'Mental' | 'Physical' | 'Goalkeeping'>>;

function defineArchetype(
  archetype: RcaArchetypeId,
  weakerFootWeight: number,
  attributeWeights: Readonly<Partial<Record<AttributeKey, number>>>
): RcaArchetypeWeightSpec {
  let sumAttributeWeights = 0;
  for (const w of Object.values(attributeWeights)) {
    if (typeof w === 'number') sumAttributeWeights += w;
  }
  return {
    archetype,
    weakerFootWeight,
    attributeWeights,
    sumAttributeWeights,
    sumTotalWeights: sumAttributeWeights + weakerFootWeight
  };
}

export const FMRTE26_RCA_ARCHETYPES = Object.fromEntries(
  (Object.entries(model.archetypes) as [RcaArchetypeId, (typeof model.archetypes)[RcaArchetypeId]][])
    .map(([id, spec]) => [id, defineArchetype(id, spec.weakerFootWeight, spec.attributeWeights)])
) as Readonly<Record<RcaArchetypeId, RcaArchetypeWeightSpec>>;

/** Missing entries are not evidence of zero; only retained explicit zero references qualify. */
export function referenceAttributeWeight(archetype: RcaArchetypeId, key: AttributeKey): number | null {
  return FMRTE26_RCA_ARCHETYPES[archetype].attributeWeights[key]
    ?? (ZERO_COST_VISIBLE_ATTRIBUTES.includes(key) ||
      (archetype === 'Goalkeeper' ? model.positionZeroAttributes.goalkeeper : model.positionZeroAttributes.outfield).includes(key) ? 0 : null);
}
