import './register-typescript.mjs';
import { writeFile } from 'node:fs/promises';
const { ATTRIBUTE_LABELS } = await import('../../packages/domain/src/player-import.ts');
const { analyzeRoles, scoreRole } = await import('../../packages/domain/src/player-analysis.ts');
const { getEditionRoles, getRoleDutyProfile } = await import('../../packages/domain/src/football-role-registry.ts');

const targets = getEditionRoles('FM2013').flatMap(role => role.positions.flatMap(position =>
  role.duties.filter(duty => duty !== 'automatic').map(duty => ({ roleId: role.id, position, duty }))));
const keys = Object.keys(ATTRIBUTE_LABELS);
const vectors = [
  {}, Object.fromEntries(keys.map(key => [key, 1])), Object.fromEntries(keys.map(key => [key, 20])),
  ...Array.from({ length: 12 }, (_, seed) => Object.fromEntries(keys.flatMap((key, i) =>
    (i + seed) % 5 === 0 ? [] : [[key, (i * 13 + seed * 7) % 23]]))),
  { finishing: 20, offTheBall: 20, acceleration: 20, pace: 20 }
];
const cases = vectors.map(attributes => ({
  attributes, ranking: analyzeRoles({ attributes }),
  duties: targets.map(target => ({ target, result: scoreRole({ attributes },
    getRoleDutyProfile('FM2013', target.roleId, target.position, target.duty)) }))
}));
await writeFile(process.argv[2], JSON.stringify(cases));
