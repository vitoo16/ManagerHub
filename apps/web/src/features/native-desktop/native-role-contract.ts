import { ROLE_PROFILES, getRoleDutyProfile, type RoleProfile } from '@managerhub/domain/football-role-registry';
import type { ScoredRole, DevelopmentRoleTarget } from '@managerhub/domain';
import { exactKeys, integer, record } from './native-contract';

export function validRole(value: unknown, profile: RoleProfile): value is ScoredRole {
  if (!record(value) || !exactKeys(value, ['id', 'title', 'slot', 'score', 'coverage', 'evidence', 'missing']) ||
      value.id !== profile.id || value.title !== profile.title || value.slot !== profile.slot ||
      (value.score !== null && !integer(value.score, 0, 100)) ||
      typeof value.coverage !== 'number' || !Number.isFinite(value.coverage) || value.coverage < 0 || value.coverage > 1 ||
      !Array.isArray(value.evidence) || !Array.isArray(value.missing)) return false;
  const entries = Object.entries(profile.demands);
  if (value.evidence.length + value.missing.length !== entries.length) return false;
  const observed = new Set<string>();
  let seen = 0;
  let previous = -1;
  for (const item of value.evidence) {
    if (!record(item) || !exactKeys(item, ['attribute', 'value', 'weight']) ||
        typeof item.attribute !== 'string' || observed.has(item.attribute) ||
        !integer(item.value, 1, 20)) return false;
    const index = entries.findIndex(([key, weight]) => key === item.attribute && weight === item.weight);
    if (index <= previous) return false;
    previous = index;
    seen += entries[index]![1];
    observed.add(item.attribute);
  }
  const missing = entries.filter(([key]) => !observed.has(key)).map(([key]) => key);
  const actualMissing = value.missing;
  const total = entries.reduce((sum, [, weight]) => sum + weight, 0);
  if (value.coverage !== seen / total) return false;
  return missing.every((key, i) => actualMissing[i] === key) && missing.length === actualMissing.length &&
    (value.score === null) === (value.coverage < 0.65);
}

export function parseNativeRoleFits(value: unknown, id: string, uid: number, target: DevelopmentRoleTarget | null): ScoredRole[] {
  const error = () => new Error('Malformed native role fit response');
  if (!record(value) || !exactKeys(value, ['id', 'uid', 'target', 'roles']) || value.id !== id || value.uid !== uid ||
      !Array.isArray(value.roles)) throw error();
  if (target === null ? value.target !== null : !record(value.target) || !exactKeys(value.target, ['position', 'roleId', 'duty']) ||
      value.target.position !== target.position || value.target.roleId !== target.roleId || value.target.duty !== target.duty) throw error();
  const requested = target && getRoleDutyProfile('FM2013', target.roleId, target.position, target.duty);
  if (target && !requested) throw error();
  const profiles = requested ? [requested] : ROLE_PROFILES;
  if (value.roles.length !== profiles.length) throw error();
  const ids = new Set<string>();
  for (const item of value.roles) {
    const profile = record(item) && profiles.find(row => row.id === item.id);
    if (!profile || !validRole(item, profile) || ids.has(profile.id)) throw error();
    ids.add(profile.id);
  }
  return value.roles as ScoredRole[];
}
