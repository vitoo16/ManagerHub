import './register-typescript.mjs';
import assert from 'node:assert/strict';
import { readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
const { ATTRIBUTE_LABELS, parsePlayerExport } = await import('../../packages/domain/src/player-import.ts');
const { makeSavedPlayerExport } = await import('../../packages/domain/src/player-library.ts');
const { portablePlayerRecordFromValue, encodePlayerArchive } = await import('../../packages/domain/src/player-archive.ts');
const { assessSquadContribution } = await import('../../packages/domain/src/recruitment-preview.ts');
const { assessScoutClubScenario } = await import('../../packages/domain/src/scout-club-scenario.ts');

const { optimizeSquad } = await import('../../packages/domain/src/squad-optimizer.ts');
const { makeSavedSquadPlans, restoreSavedSquadPlans } = await import('../../packages/domain/src/squad-plan-library.ts');
const { compareSquadScenarios } = await import('../../packages/domain/src/squad-scenarios.ts');

const [action, root] = process.argv.slice(2);
const time = '2026-12-05T08:00:00.000Z';
const positions = ['GK', 'D (L)', 'D (C)', 'D (C)', 'D (R)', 'CM/DM', 'CM/DM', 'M (C)', 'AM (L)', 'AM (R)', 'ST (C)', 'AM (C)'];
const labels = Object.values(ATTRIBUTE_LABELS);
const pool = (prefix, club, count, skill = 12) => positions.slice(0, count).map((pos, i) => [prefix + i, pos, club, skill]);
const records = {
  mixed: [...pool('home', 'Hải Phòng', 12), ...pool('gap', 'Gap', 10),
    ['strong', 'ST (C)', 'Away', 19], ['weak', 'ST (C)', 'Away', 1],
    ['unknown', 'ST (C)', '', 16], ['sparse', 'ST (C)', 'Away', null],
    ['unsupported', 'Sweeper?', 'Away', 20],
  ],
  limited: pool('only', 'Solo', 11),
  sparse: pool('missing', 'Solo', 11, null),
};
const queries = [
  ['mixed', 'strong', '4-3-3', null, 'comparison-ready'],
  ['mixed', 'strong', '4-2-3-1', null, 'comparison-ready'],
  ['mixed', 'weak', '4-3-3', null, 'not-selected'],
  ['mixed', 'unsupported', '4-3-3', null, 'not-selected'],
  ['limited', 'only0', '4-3-3', null, 'required-for-complete-xi'],
  ['limited', 'only0', '4-2-3-1', null, 'insufficient-data'],
  ['sparse', 'missing0', '4-3-3', null, 'insufficient-data'],
  ['mixed', 'absent', '4-3-3', null, 'player-not-found'],
  ['mixed', 'strong', '4-3-3', 'Hải Phòng', 'changes-xi'],
  ['mixed', 'strong', '4-2-3-1', 'Hải Phòng', 'changes-xi'],
  ['mixed', 'weak', '4-3-3', 'Hải Phòng', 'not-selected'],
  ['mixed', 'strong', '4-3-3', 'Gap', 'fills-xi-gap'],
  ['mixed', 'strong', '4-2-3-1', 'Gap', 'incomplete-xi'],
  ['mixed', 'sparse', '4-3-3', 'Gap', 'incomplete-xi'],
  ['mixed', 'unknown', '4-3-3', 'Hải Phòng', 'candidate-club-unknown'],
  ['mixed', 'home0', '4-3-3', 'Hải Phòng', 'already-in-club'],
  ['mixed', 'strong', '4-3-3', 'hải phòng', 'club-not-found'],
  ['mixed', 'absent', '4-3-3', 'Gap', 'candidate-not-found'],
];
function evaluate(players, id, formation, club) {
  return club === null
    ? { kind: 'contribution', result: assessSquadContribution(players, id, formation) }
    : { kind: 'clubTrial', result: assessScoutClubScenario(players, club, id, formation) };
}
if (action === 'generate') {
  for (const [key, rows] of Object.entries(records)) {
    const csv = ['Name,Position,Club,' + labels.join(','), ...rows.map(([name, position, club, skill]) =>
      [name, position, club, ...labels.map((_, i) => skill === null ? (i === 0 ? 18 : '-') : skill)].join(','))].join('\n');
    const dataset = parsePlayerExport(csv, key + '.csv', time);
    assert.equal(dataset.players.length, rows.length);
    await writeFile(join(root, key + '.archive.json'),
      encodePlayerArchive(await portablePlayerRecordFromValue(makeSavedPlayerExport(dataset, key, time))));
    await writeFile(join(root, key + '.dataset.json'), JSON.stringify(dataset));
  }
  const cases = [];
  for (const [key, name, formation, club, expectedStatus] of queries) {
    const { players } = JSON.parse(await readFile(join(root, key + '.dataset.json'), 'utf8'));
    const id = players.find(player => player.name === name)?.id ?? 'absent';
    const expected = evaluate(players, id, formation, club);
    assert.equal(expected.result.status, expectedStatus, [key, name, formation, club].join(' / '));
    cases.push({ key, id, formation, club });
  }
  await writeFile(join(root, 'planning-cases.json'), JSON.stringify(cases));
  const squadCases = [];
  for (const key of ['mixed', 'limited', 'sparse']) {
    const { players } = JSON.parse(await readFile(join(root, key + '.dataset.json'), 'utf8'));
    const id = name => players.find(player => player.name === name).id;
    const plan = (formation = '4-3-3', lockedSlots = {}, excludedPlayerIds = []) =>
      ({ formation, lockedSlots, excludedPlayerIds });
    const pairs = [[plan(), plan()], [plan(), plan('4-2-3-1')]];
    if (key === 'mixed') pairs.push(
      [plan(), plan('4-3-3', { st: id('weak') }, [id('strong')])],
      [plan('4-3-3', { st: id('strong') }), plan('4-3-3', { st: id('unknown') })],
      [plan('4-2-3-1', { st: id('strong') }), plan('4-2-3-1', { st: id('weak') })],
      [plan(), plan('4-3-3', { st: id('sparse') })],
      [plan(), plan('4-3-3', { st: id('unsupported') })],
    );
    if (key === 'limited') pairs.push([plan(), plan('4-3-3', {}, [id('only0')])]);
    for (const plans of pairs) squadCases.push({ key, plans });
  }
  await writeFile(join(root, 'squad-cases.json'), JSON.stringify(squadCases));
} else if (action === 'verify') {
  const cases = JSON.parse(await readFile(join(root, 'planning-cases.json'), 'utf8'));
  const actual = JSON.parse(await readFile(join(root, 'planning-actual.json'), 'utf8'));
  assert.equal(actual.length, cases.length);
  // Float coverage calculations use equivalent IEEE-754 sums, with a tiny
  // tolerance only on coverage; all identities, scores, nulls and reasons exact.
  const normalized = value => JSON.parse(JSON.stringify(value, (key, v) =>
    key === 'coverage' && typeof v === 'number' ? Math.round(v * 1e12) / 1e12 : v));
  for (const [i, { key, id, formation, club }] of cases.entries()) {
    const { players } = JSON.parse(await readFile(join(root, key + '.dataset.json'), 'utf8'));
    const expected = evaluate(players, id, formation, club);
    assert.deepEqual(normalized(actual[i]), normalized(expected), JSON.stringify(cases[i]));
    for (const solution of [actual[i].result.baseline, actual[i].result.withoutPlayer, actual[i].result.before, actual[i].result.after]) {
      if (!solution) continue;
      assert.equal(solution.diagnostics.length, 11);
      assert.equal(solution.lineup.length, solution.complete ? 11 : 0);
      assert.equal(new Set(solution.lineup.map(row => row.playerId)).size, solution.lineup.length);
    }
  }
  const squadCases = JSON.parse(await readFile(join(root, 'squad-cases.json'), 'utf8'));
  const actualSquads = JSON.parse(await readFile(join(root, 'squad-actual.json'), 'utf8'));
  assert.equal(actualSquads.length, squadCases.length);
  for (const [i, { key, plans }] of squadCases.entries()) {
    const { players } = JSON.parse(await readFile(join(root, key + '.dataset.json'), 'utf8'));
    const solutions = plans.map(plan => optimizeSquad(players, plan.formation, plan));
    const comparison = compareSquadScenarios(...solutions);
    assert.deepEqual(normalized(actualSquads[i]), normalized({playerCount: players.length, solutions, comparison}), JSON.stringify(squadCases[i]));
  }
  console.log(squadCases.length + ' constrained same-export A/B scenarios match TypeScript exactly (coverage tolerance only).');
  console.log(cases.length + ' actual Rust same-export XI and club scenarios match TypeScript, including sparse, missing and incomplete cases.');
} else if (action === 'verify-storage') {
  const dataset = JSON.parse(await readFile(join(root, 'mixed.dataset.json'), 'utf8'));
  const saved = JSON.parse(await readFile(join(root, 'squad-saved.json'), 'utf8'));
  const expected = await makeSavedSquadPlans(dataset, saved.plans, 'B', time);
  assert.deepEqual(saved, expected);
  assert.deepEqual(await restoreSavedSquadPlans(saved, dataset), expected);
  const other = JSON.parse(await readFile(join(root, 'limited.dataset.json'), 'utf8'));
  await assert.rejects(() => restoreSavedSquadPlans(saved, other), /different_player_export/);
  console.log('Native imported A/B saved record restores with the canonical browser codec and rejects a different dataset.');
} else throw new Error('Unknown player-planning oracle action');
