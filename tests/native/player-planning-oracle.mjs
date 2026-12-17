import './register-typescript.mjs';
import assert from 'node:assert/strict';
import { readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
const { ATTRIBUTE_LABELS, parsePlayerExport } = await import('../../packages/domain/src/player-import.ts');
const { makeSavedPlayerExport } = await import('../../packages/domain/src/player-library.ts');
const { portablePlayerRecordFromValue, encodePlayerArchive } = await import('../../packages/domain/src/player-archive.ts');
const { assessSquadContribution } = await import('../../packages/domain/src/recruitment-preview.ts');
const { assessScoutClubScenario } = await import('../../packages/domain/src/scout-club-scenario.ts');

const { optimizeSquad, eligibleSlotCandidates, declaredPositions, FORMATIONS } = await import('../../packages/domain/src/squad-optimizer.ts');
const { makeSavedSquadPlans, restoreSavedSquadPlans } = await import('../../packages/domain/src/squad-plan-library.ts');
const { compareSquadScenarios } = await import('../../packages/domain/src/squad-scenarios.ts');

const { createSquadPlansCsv } = await import('../../packages/domain/src/squad-plan-report.ts');
const { createUserArtifactArchive, decodeUserArtifactArchive } = await import('../../packages/domain/src/user-artifact-archive.ts');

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
  formula: [...pool('safe', 'Home', 12), ['=2+2', 'ST (C)', 'Away', 20]],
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
    if (key === 'mixed') {
      squadCases.push(
        { key, club: 'Hải Phòng', plans: [plan(), plan('4-3-3', {st: id('home10')}, [id('home0')])] },
        { key, club: 'Hải Phòng', plans: [plan(), plan('4-2-3-1')] },
        { key, club: 'Gap', plans: [plan(), plan('4-2-3-1')] },
        { key, club: 'Away', plans: [plan(), plan('4-3-3', {st: id('strong')})] },
      );
    }
  }
  await writeFile(join(root, 'squad-cases.json'), JSON.stringify(squadCases));
  const candidates = [
    ['mixed', '4-3-3', 'st', ''],
    ['mixed', '4-3-3', 'st', 'AWAY'],
    ['mixed', '4-2-3-1', 'gk', 'hải phòng'],
    ['mixed', '4-2-3-1', 'lb', 'D (L)'],
    ['mixed', '4-3-3', 'st', 'not-present'],
    ['mixed', '4-3-3', 'st', 'sparse'],
    ['mixed', '4-3-3', 'st', 'unsupported'],
    ['limited', '4-3-3', 'gk', ''],
    ['sparse', '4-2-3-1', 'st', ''],
    ['formula', '4-3-3', 'st', '=2+2'],
  ].map(row => [...row, null]);
  candidates.push(
    ['mixed', '4-3-3', 'st', '', 'Hải Phòng'],
    ['mixed', '4-3-3', 'st', 'away', 'Hải Phòng'],
    ['mixed', '4-3-3', 'st', '', 'Away'],
    ['mixed', '4-2-3-1', 'gk', '', 'Gap'],
    ['mixed', '4-3-3', 'st', '', 'Gap'],
  );
  await writeFile(join(root, 'candidate-cases.json'), JSON.stringify(candidates));
  const {players} = JSON.parse(await readFile(join(root, 'formula.dataset.json'), 'utf8'));
  const gk = players.find(p => p.name === 'safe0').id;
  const plans = [
    { formation:'4-3-3', lockedSlots:{}, excludedPlayerIds:[] },
    { formation:'4-2-3-1', lockedSlots:{}, excludedPlayerIds:[gk] }
  ];
  await writeFile(join(root, 'csv-plans.json'), JSON.stringify(plans));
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
  for (const [i, { key, plans, club }] of squadCases.entries()) {
    let { players } = JSON.parse(await readFile(join(root, key + '.dataset.json'), 'utf8'));
    if (club) players = players.filter(p => p.club === club);
    const solutions = plans.map(plan => optimizeSquad(players, plan.formation, plan));
    const comparison = compareSquadScenarios(...solutions);
    assert.deepEqual(normalized(actualSquads[i]), normalized({playerCount: players.length, ...(club ? {club} : {}), solutions, comparison}), JSON.stringify(squadCases[i]));
  }
  // Independent reference: filter out the complete XI and explicit exclusions,
  // then rank with the browser's canonical per-slot role scorer. Exact maximum
  // simultaneous coverage uses a player-by-player reachable-slot bitmask DP.
  const actualReserves = JSON.parse(await readFile(join(root, 'reserve-actual.json'), 'utf8'));
  const expectedReserves = [];
  for (const {key, plans, club} of squadCases) {
    let {players} = JSON.parse(await readFile(join(root, key + '.dataset.json'), 'utf8'));
    if (club) players = players.filter(p => p.club === club);
    for (const [n, plan] of plans.entries()) {
      const baseline = optimizeSquad(players, plan.formation, plan);
      const result = {club: club ?? null, active: n === 0 ? 'A' : 'B', formation: plan.formation, depth: null};
      if (baseline.complete) {
        const unavailable = new Set([...plan.excludedPlayerIds, ...baseline.lineup.map(a => a.playerId)]);
        const reserves = players.filter(p => !unavailable.has(p.id));
        const distinctEligible = new Set();
        const edges = new Map();
        const rows = baseline.lineup.map((starter, i) => {
          const slot = starter.slot;
          const eligible = reserves.filter(p => declaredPositions(p.position).has(slot.position));
          for (const p of eligible) distinctEligible.add(p.id);
          const scored = eligibleSlotCandidates(reserves, slot, '', 200);
          assert.ok(reserves.length < 200);
          for (const p of scored) edges.set(p.playerId, (edges.get(p.playerId) ?? 0) | 1 << i);
          return {starter, eligible: eligible.length, scored: scored.length, candidates: scored.slice(0,3)};
        });
        let masks = new Set([0]);
        for (const edge of edges.values()) {
          const next = new Set(masks);
          for (const mask of masks) for (let i = 0; i < 11; i++) {
            const bit = 1 << i;
            if ((edge & bit) && !(mask & bit)) next.add(mask | bit);
          }
          masks = next;
        }
        result.depth = {rows, distinctEligible: distinctEligible.size, distinctScored: edges.size,
          coveredSlots: rows.filter(r => r.scored > 0).length,
          simultaneousSlots: Math.max(...[...masks].map(m => m.toString(2).replaceAll('0','').length))};
      }
      expectedReserves.push(result);
    }
  }
  assert.equal(actualReserves.length, expectedReserves.length);
  for (let i = 0; i < expectedReserves.length; i++) {
    assert.deepEqual(normalized(actualReserves[i]), normalized(expectedReserves[i]), 'Reserve case ' + i);
  }
  console.log(actualReserves.length + ' native reserve-depth reports match browser role scoring and independent exact coverage.');
  const actualTrials = JSON.parse(await readFile(join(root, 'reserve-trial-actual.json'), 'utf8'));
  const expectedTrials = [];
  for (const [caseIndex, reserveReport] of expectedReserves.entries()) {
    const {key, plans, club} = squadCases[Math.floor(caseIndex / 2)];
    const plan = plans[caseIndex % 2];
    let {players} = JSON.parse(await readFile(join(root, key + '.dataset.json'), 'utf8'));
    if (club) players = players.filter(p => p.club === club);
    const baseline = optimizeSquad(players, plan.formation, plan);
    for (const row of reserveReport.depth?.rows ?? []) {
      for (const candidate of row.candidates) {
        const slotId = row.starter.slot.id;
        const reserveId = candidate.playerId;
        const alternate = {
          formation: plan.formation,
          lockedSlots: Object.fromEntries(baseline.lineup.map(a => [a.slot.id, a.slot.id === slotId ? reserveId : a.playerId])),
          excludedPlayerIds: [...new Set([...plan.excludedPlayerIds, row.starter.playerId])].sort(),
        };
        const solution = optimizeSquad(players, plan.formation, alternate);
        assert.equal(solution.complete, true);
        const comparison = compareSquadScenarios(baseline, solution);
        assert.equal(comparison.changedSlots, 1);
        const report = {solution, comparison, absent: [row.starter],
          incoming: solution.lineup.filter(a => a.playerId === reserveId),
          releasedPins: Object.keys(plan.lockedSlots).filter(slot => plan.lockedSlots[slot] === row.starter.playerId).sort()};
        expectedTrials.push({caseIndex, slotId, reserveId, result: {club: club ?? null, active: reserveReport.active, formation: plan.formation, report}});
      }
    }
  }
  assert.ok(expectedTrials.length > 0);
  assert.deepEqual(normalized(actualTrials), normalized(expectedTrials));
  console.log(actualTrials.length + ' native direct reserve trials match independently reconstructed browser optimizer plans.');

  const casesForSlot = JSON.parse(await readFile(join(root, 'candidate-cases.json'), 'utf8'));
  const candidateActual = JSON.parse(await readFile(join(root, 'candidate-actual.json'), 'utf8'));
  assert.equal(candidateActual.length, casesForSlot.length);
  for (const [i, [key, formation, slotId, query, club]] of casesForSlot.entries()) {
    let {players} = JSON.parse(await readFile(join(root, key + '.dataset.json'), 'utf8'));
    if (club) players = players.filter(p => p.club === club);
    const slot = FORMATIONS[formation].find(slot => slot.id === slotId);
    const term = query.toLocaleLowerCase().trim();
    const matches = players.filter(p => [p.name, p.club, p.position].some(v => (v ?? '').toLocaleLowerCase().includes(term)) && declaredPositions(p.position).has(slot.position));
    const candidates = eligibleSlotCandidates(players, slot, query);
    const records = candidates.map(c => {
      const p = players.find(p => p.id === c.playerId);
      return {...c, club:p.club ?? null, position:p.position ?? null};
    });
    assert.deepEqual(normalized(candidateActual[i]), normalized({formation, ...(club ? {club} : {}), slotId, query, total: records.length, declared: matches.length, records}), JSON.stringify(casesForSlot[i]));
  }
  console.log(casesForSlot.length + ' imported slot candidate searches match the TypeScript optimizer.');
  const formula = JSON.parse(await readFile(join(root, 'formula.dataset.json'), 'utf8'));
  const plans = JSON.parse(await readFile(join(root, 'csv-plans.json'), 'utf8'));
  const [A,B] = plans.map(plan => optimizeSquad(formula.players, plan.formation, plan));
  assert.equal(A.complete, true);
  assert.equal(B.complete, false);
  const csv = await readFile(join(root, 'squad-report.csv'), 'utf8');
  assert.equal(csv, createSquadPlansCsv(formula, {A,B}));
  assert.ok(csv.includes(String.fromCharCode(34, 39) + '=2+2"'));
  const clubPlayers = formula.players.filter(p => p.club === 'Home');
  const [clubA,clubB] = plans.map(plan => optimizeSquad(clubPlayers, plan.formation, plan));
  const clubCsv = await readFile(join(root, 'club-squad-report.csv'), 'utf8');
  assert.equal(clubCsv, createSquadPlansCsv({...formula, players: clubPlayers}, {A:clubA,B:clubB})
    .replaceAll('game_export (provisional)', 'game_export (provisional; observed club: Home)')
    .replaceAll('User-exported provisional attributes; role-fit heuristic only.', 'User-exported provisional attributes; exact observed club group, not verified membership. Role-fit heuristic only.'));
  assert.ok(!clubCsv.includes('=2+2'));
  console.log('Club CSV uses only exact observed club members and identifies the scope.');
  console.log('Native complete / incomplete A/B CSV equals browser output and neutralizes a formula-like player name.');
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
  await writeFile(join(root, 'browser-squad-backup.json'), await createUserArtifactArchive('squad_plans', JSON.stringify(expected)));
  console.log('Native imported A/B saved record restores with the canonical browser codec and rejects a different dataset.');
} else if (action === 'verify-backup') {
  const native = await decodeUserArtifactArchive(await readFile(join(root, 'native-squad-backup.json'), 'utf8'), 'squad_plans');
  const saved = await readFile(join(root, 'squad-saved.json'), 'utf8');
  assert.equal(native.raw, saved);
  const dataset = JSON.parse(await readFile(join(root, 'mixed.dataset.json'), 'utf8'));
  assert.deepEqual(await restoreSavedSquadPlans(JSON.parse(native.raw), dataset), JSON.parse(saved));
  console.log('Native squad archive is accepted by the browser envelope and exact dataset validator.');
} else throw new Error('Unknown player-planning oracle action');
