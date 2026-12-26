// Offline comparison of installed RCA weights, never a formula certification.
import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { pathToFileURL } from 'node:url';
import model from '../../packages/domain/src/rca-model.json' with { type: 'json' };
import { referenceAttributeWeight } from '../../packages/domain/src/rca-weights.ts';

const names = new Map(Object.entries({
  aerialReach: 'AerialAbility', jumpingReach: 'Jumping', workRate: 'Workrate',
  freeKickTaking: 'Freekicks', longThrows: 'Longthrows', injuryProneness: 'InjuryProness',
  professionalism: 'Professional'
}));
const sourceName = key => names.get(key) ?? key[0].toUpperCase() + key.slice(1);
const keys = obj => obj && typeof obj === 'object' && !Array.isArray(obj) ? Object.keys(obj) : [];

export function compareRcaReference(data) {
  const mismatches = [];
  let checked = 0;
  function compare(path, expected, observed) {
    checked++;
    if (expected == null || observed !== expected) mismatches.push({ path, expected, observed: observed ?? null });
  }
  function shape(path, object, expected) {
    for (const key of keys(object)) {
      if (!expected.includes(key)) mismatches.push({ path: path + '.' + key, unexpected: true });
    }
  }
  const version = model.profiles.FM2026.settingsVersion;
  if (data?.SettingsVersion !== version) mismatches.push({ path: 'SettingsVersion', expected: version });
  const roles = Object.keys(model.archetypes);
  shape('Attributes', data?.Attributes, roles);
  for (const role of roles) {
    const observed = data?.Attributes?.[role];
    const expected = new Map();
    function add(group, key, value) {
      const entries = expected.get(group) ?? new Map();
      entries.set(sourceName(key), value);
      expected.set(group, entries);
    }
    for (const [key, group] of Object.entries(model.attributeGroups)) {
      if (key === 'punching') continue; // same FM field as tendencyToPunch
      const section = (group === 'Goalkeeping' ? 'GoalKeeper' : group) + 'Attributes';
      add(section, key, referenceAttributeWeight(role, key));
    }
    for (const key of model.zeroCostHiddenTraits) add('HiddenAttributes', key, 0);
    for (const key of model.zeroCostPersonalityTraits) add('PersonalityAttributes', key, 0);
    // Feet are priced through the separate WeakerFoot term, never twice.
    for (const foot of ['leftFoot', 'rightFoot']) add('PhysicalAttributes', foot, 0);
    shape(role, observed, ['WeakerFoot', ...expected.keys()]);
    compare(role + '.WeakerFoot', model.archetypes[role].weakerFootWeight, observed?.WeakerFoot?.Weight);
    for (const [group, entries] of expected) {
      const section = observed?.[group];
      shape(role + '.' + group, section, [...entries.keys()]);
      for (const [key, value] of entries) {
        compare([role, group, key].join('.'), value, section?.[key]?.Weight);
      }
    }
  }
  return { version, archetypes: roles.length, checked, mismatches, formulaVerified: false };
}

if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) {
  if (!process.argv[2]) throw Error('Supply the local Ratings/rca.json path');
  const bytes = readFileSync(process.argv[2]);
  const report = compareRcaReference(JSON.parse(bytes.toString('utf8').replace(/^\uFEFF/, '')));
  console.log(JSON.stringify({ sha256: createHash('sha256').update(bytes).digest('hex'), ...report }));
  if (report.mismatches.length) process.exitCode = 1;
}
