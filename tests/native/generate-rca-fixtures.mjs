import './register-typescript.mjs';
import { writeFile } from 'node:fs/promises';
const { evaluatePlayerRca, getAttributeRcaWeight, FM2013_RCA_EDITION_PROFILE } =
  await import('../../packages/domain/src/rca-engine.ts');
const { remainingPotential } = await import('../../packages/domain/src/ability-budget.ts');
const { ATTRIBUTE_GROUP_BY_KEY } = await import('../../packages/domain/src/rca-weights.ts');
const output = process.argv[2];
if (!output) throw new Error('Pass a temporary RCA fixture path.');
const keys = Object.keys(ATTRIBUTE_GROUP_BY_KEY);
const positions = FM2013_RCA_EDITION_PROFILE.positionsSupported;
const all = value => Object.fromEntries(keys.map(key => [key, value]));
const full = { attributes: all(12), positions: { ST: 20 }, leftFoot: 18, rightFoot: 7, actualCa: 100, potentialAbility: 145 };
const vectors = [
  { ...full, attributes: all(1) },
  { ...full, attributes: all(20), leftFoot: 20, rightFoot: 20, potentialAbility: 10 },
  full,
  { ...full, attributes: {}, positions: {}, leftFoot: null, rightFoot: null },
  { ...full, positions: { GK: 20, ST: 20, SW: 20, MC: 17 } },
  { ...full, positions: { MC: 14, AMR: 14, DL: 5 }, leftFoot: null },
  { ...full, positions: {}, attributes: { ...full.attributes, handling: 19, finishing: 3 } },
  { ...full, positions: {}, attributes: { ...full.attributes, handling: 21, finishing: 3 }, rightFoot: 7.5 },
  { ...full, positions: { MC: 20 }, actualCa: 0, potentialAbility: -8 },
  { ...full, positions: { GK: 20 }, leftFoot: 16, rightFoot: 18 },
  ...Array.from({ length: 18 }, (_, seed) => ({
    attributes: Object.fromEntries(keys.flatMap((key, i) => {
      const n = ((i + 3) * (seed + 7) * 37 + seed * seed) % 23;
      return (i + seed) % (seed % 6 + 2) === 0 ? [] : [[key, n]];
    })),
    positions: Object.fromEntries(positions.map((pos, i) => [pos, ((i + 2) * (seed + 1)) % 20 + 1])),
    leftFoot: seed % 5 ? seed + 1 : null, rightFoot: 20 - seed,
    actualCa: 80 + seed, potentialAbility: seed % 4 ? 150 : -5
  }))
];
const cases = [];
function add(player, options) {
  cases.push({ player, options, expected: evaluatePlayerRca(player, options),
    remaining: remainingPotential(player.actualCa, player.potentialAbility) });
}
for (const player of vectors) {
  for (const position of [null, ...positions]) add(player, { edition: 'FM2013', build: '13.3.3f359652', targetPositionOverride: position });
}
for (const options of [
  {}, { edition: 'FM2013' }, { edition: 'FM2013', build: '13.3.3' },
  { edition: 'FM2013', build: '13.3.2' }, { edition: 'FM2014', build: '14.3.0' },
  { edition: 'FM2026', build: '26.3.2-build41' }, { edition: 'FM26', build: '26.3.2' },
  { edition: 'FM2026', build: '26.3.2', targetPositionOverride: 'SW' },
  { edition: 'FM2013', build: '13.3.3f359652', targetPositionOverride: 'INVALID' },
  { edition: 'FM2013', build: '13.3.3f359652', targetPositionOverride: '' },
  { edition: '', build: '13.3.3' }, { edition: 'FM2013', build: '' }
]) add(full, options);
add({ ...full, positions: { INVALID: 20 } }, { edition: 'FM2013', build: '13.3.3' });
add({ ...full, positions: { INVALID: 21, ST: 20 } }, { edition: 'FM2013', build: '13.3.3' });
const weights = positions.flatMap(position => [...keys, 'unknown'].map(attribute => ({
  position, attribute, expected: getAttributeRcaWeight(position, attribute, 'FM2013', '13.3.3')
})));
await writeFile(output, JSON.stringify({ cases, weights }), { flag: 'wx' });
