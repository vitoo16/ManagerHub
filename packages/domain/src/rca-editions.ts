import type { RcaArchetypeId, RcaEditionProfile } from './rca-types';
import model from './rca-model.json' with { type: 'json' };

export const FM2013_RCA_EDITION_PROFILE = model.profiles.FM2013 as RcaEditionProfile;
export const FM2026_RCA_EDITION_PROFILE = model.profiles.FM2026 as RcaEditionProfile;

export function getRcaEditionProfile(edition: string | null | undefined): RcaEditionProfile | null {
  if (edition === 'FM2013') return FM2013_RCA_EDITION_PROFILE;
  if (edition === 'FM2026' || edition === 'FM26') return FM2026_RCA_EDITION_PROFILE;
  return null;
}

/** Historical FM2013 affine values; never substitute them for another edition. */
export const FM2013_ADVISORY_COEFFICIENTS: Readonly<Record<RcaArchetypeId, { intercept: number; slope: number }>> = model.fm2013Coefficients;
export const FM2013_HISTORICAL_UNIVERSAL = model.historicalUniversal;
