import type { AttributeKey } from './player-import';
import rawRoles from './fm2013-roles.json' with {type: 'json'};

export interface RoleProfile {
  readonly id: string;
  readonly title: string;
  readonly slot: string;
  readonly demands: Readonly<Partial<Record<AttributeKey, number>>>;
}

export const FM2013_ROLE_POSITIONS = ['GK', 'SW', 'DL', 'DC', 'DR', 'WBL', 'WBR', 'DM', 'ML', 'MC', 'MR', 'AML', 'AMC', 'AMR', 'ST'] as const;
export type RolePosition = typeof FM2013_ROLE_POSITIONS[number];
export type RoleDuty = 'defend' | 'support' | 'attack' | 'stopper' | 'cover' | 'automatic';

export const FM2013_ROLE_REFERENCES = {
  fm13Duties: { title: 'From the Marshes — FM13 roles and duties (2013)', url: 'https://fromthemarshesfm.wordpress.com/2013/03/19/how-to-understand-and-use-player-roles-and-duties/' },
  fm13Attributes: { title: 'FM 2013 — A Simple Guide (2013)', url: 'https://community.sports-interactive.com/forums/topic/274736-fm-2013-a-simple-guide/' },
  fm13Specialists: { title: 'How to Play FM13 — specialist roles (2012)', url: 'https://community.sports-interactive.com/forums/topic/268248-how-to-play-fm13-a-twelve-step-guide/page/3/' },
  predecessor: { title: 'FM Base — Player Roles/Duties (2011)', url: 'https://fm-base.co.uk/threads/player-roles-duties-explained.76169/' }
} as const;
export type RoleReference = keyof typeof FM2013_ROLE_REFERENCES;

export interface EditionRole extends RoleProfile {
  readonly edition: 'FM2013';
  readonly nativeTitle: string;
  readonly positions: readonly RolePosition[];
  readonly duties: readonly RoleDuty[];
  readonly dutyImportance: Readonly<Partial<Record<RoleDuty, RoleProfile['demands']>>>;
  readonly baseline: boolean;
  readonly provenance: 'community-reference';
  readonly references: readonly RoleReference[];
  readonly importanceModel: 'managerhub-role-importance-v1';
}

function entry(profile: RoleProfile, nativeTitle: string, positions: readonly RolePosition[], duties: readonly RoleDuty[],
  dutyImportance: EditionRole['dutyImportance'], baseline = false): EditionRole {
  const references: readonly RoleReference[] = profile.id === 'sweeper' || profile.id === 'libero'
    ? ['fm13Specialists', 'predecessor']
    : ['fm13Duties', 'predecessor'];
  return { ...profile, edition: 'FM2013', nativeTitle, positions, duties, dutyImportance, baseline,
    references, provenance: 'community-reference', importanceModel: 'managerhub-role-importance-v1' };
}

/** Community-documented FM13 candidates. Native per-build menu parity remains unverified.
 * Importance numbers are ManagerHub-authored, NOT SI values or CA costs.
 * Existing ten generic baseline scores and IDs are intentionally unchanged.
 */
const FM2013_ROLES: readonly EditionRole[] = rawRoles.map(row => entry({
  id: row.id, title: row.title, slot: row.slot, demands: Object.fromEntries(row.demands)
}, row.nativeTitle, row.positions as RolePosition[], row.duties as RoleDuty[],
Object.fromEntries(Object.entries(row.dutyImportance).map(([duty, weights]) => [duty, Object.fromEntries(weights ?? [])])), row.baseline));

export const ROLE_PROFILES: readonly RoleProfile[] = FM2013_ROLES.filter(role => role.baseline)
  .map(({ id, title, slot, demands }) => ({ id, title, slot, demands }));

export function getEditionRoles(edition: string): readonly EditionRole[] {
  return edition === 'FM2013' ? FM2013_ROLES : [];
}

export function getRoleDutyProfile(edition: string, id: string, position: RolePosition, duty: RoleDuty): RoleProfile | null {
  const role = getEditionRoles(edition).find(item => item.id === id);
  if (!role || !role.positions.includes(position) || !role.duties.includes(duty) || duty === 'automatic') return null;
  return { id: role.id, title: role.nativeTitle, slot: position, demands: { ...role.demands, ...role.dutyImportance[duty] } };
}
