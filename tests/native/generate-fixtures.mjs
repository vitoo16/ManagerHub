import './register-typescript.mjs';
import { createHash } from 'node:crypto';
import { join } from 'node:path';
import { writeFile } from 'node:fs/promises';

const { buildSyntheticFm2013Save, SYNTHETIC_TEST_HMAC_KEY } =
  await import('../../packages/domain/src/fm2013-offline/synthetic.ts');
const { parseFm2013Container, extractFm2013Member, parseSaveGameSummary } =
  await import('../../packages/domain/src/fm2013-offline/afe-container.ts');
const { parseFm2013GameDb } = await import('../../packages/domain/src/fm2013-offline/game-db-parser.ts');
const { OBSERVED_FM2013_GAME_DB_VERSIONS } = await import('../../packages/domain/src/fm2013-offline/types.ts');
const { SAVE_COMPATIBILITY_PROFILES } = await import('../../packages/domain/src/save-compatibility.ts');

const directory = process.argv[2];
if (!directory) throw new Error('A temporary fixture output directory is required.');
const sha = bytes => createHash('sha256').update(bytes).digest('hex');
const cases = [];
for (const profile of SAVE_COMPATIBILITY_PROFILES.filter(profile => profile.family === 'afe' && profile.verification === 'verified')) {
  for (const compressed of [false, true]) {
    cases.push({ file: `${profile.build}-${compressed ? 'compressed' : 'plain'}.fm`,
      spec: { gameVersion: profile.build, compressed } });
  }
}
cases.push({ file: 'without-summary.fm', spec: { omitSummary: true } });
for (const gameDbVersion of OBSERVED_FM2013_GAME_DB_VERSIONS) {
  for (const compressed of [false, true]) cases.push({
    file: `schema-${gameDbVersion.toString(16)}-${compressed ? 'compressed' : 'plain'}.fm`,
    spec: { gameDbVersion, compressed }
  });
}
cases.push({ file: 'person-boundaries.fm', spec: {
  staffDataBytes: [Uint8Array.from({ length: 41 }, (_, i) => (i * 17 + 193) % 256), null],
  players: [
  { uid: 321001, firstName: 'Zero', lastName: 'Boundary', birthDoy: -1, birthYear: 1990, nationRow: -1, clubRow: -1,
    ca: 0, pa: -9, rep: 0, wageGbp: 0, marketValueGbp: -1, heightCm: 119, weightKg: 141,
    squadNumber: 255, positions: { DC: 14, DL: 14 }, baseAttr: 1, hiddenBase: 20, personality: null },
  { uid: 321002, firstName: 'Leap', lastName: 'Boundary', birthDoy: 59, birthYear: 1992, nationRow: 1, clubRow: 0,
    ca: 200, pa: 200, rep: 9999, wageGbp: -1, marketValueGbp: 0, heightCm: 230, weightKg: 40,
    squadNumber: 99, positions: { DC: 20, DR: 20, DL: 20, WBR: 20, SW: 20, ST: 20 }, baseAttr: 20, hiddenBase: 1,
    playingDataBytes: Uint8Array.from({ length: 69 }, (_, i) => (i * 13 + 1) % 121),
    personality: [0, 1, 20, 21, 5, 15, 9, 13], staffDataRow: 0 }
] } });
cases.push({ file: 'organization-boundaries.fm', spec: {
  competitionName: null,
  clubs: [
    { uid: 9001, fullName: 'Northbridge Athletic', shortName: '', nationRow: 0, yearFounded: 1799,
      balanceGbp: -12345, transferBudgetGbp: 0, weeklyWageBudgetGbp: 0, reputation: 0,
      financeType: 'basic', facilities: [0, 20, 21, 1], nickname: 'The Bridge', stadiumName: null, coordinates: [NaN, 181] },
    { uid: 9002, fullName: 'Harbor City', shortName: 'Harbor', nationRow: 1, yearFounded: 2100,
      balanceGbp: 0, transferBudgetGbp: -1, weeklyWageBudgetGbp: 0, reputation: 9999,
      financeType: 'full', stadiumName: '  Harbor Park  ', coordinates: [90, -180], teamType: 1 },
    { uid: 9003, fullName: 'No Finance', shortName: 'NF', nationRow: -1, yearFounded: 2101,
      balanceGbp: 0, transferBudgetGbp: 0, weeklyWageBudgetGbp: 0, reputation: -1,
      financeType: 'none', nationalTeam: true, stadiumName: '  ' }
  ]
} });
cases.push({ file: 'organization-aggregation.fm', spec: {
  clubs: Array.from({ length: 9 }, (_, i) => ({
    uid: 9001 + i, fullName: `Synthetic Club ${i}`, shortName: i < 2 ? 'Twin name' : `Club ${i}`,
    nationRow: i % 2, yearFounded: 1900, balanceGbp: 0, transferBudgetGbp: 0, weeklyWageBudgetGbp: 0,
    reputation: 1000 + i, teamType: i === 0 ? 2 : 0
  })),
  extraTeams: [
    { clubRow: 0, uid: 9901, teamType: 0, reputation: 5000 },
    { clubRow: 0, uid: 9902, teamType: 0, reputation: 6000 }
  ]
} });
const manifest = [];
for (const { file, spec } of cases) {
  const bytes = await buildSyntheticFm2013Save(spec);
  const container = await parseFm2013Container(bytes);
  const members = [];
  for (const member of container.allMembers) {
    const raw = await extractFm2013Member(bytes, container, member.filename);
    if (!raw) throw new Error('Expected a root member.');
    members.push({ path: member.fullPath, offset: member.offset, storedBytes: member.storedBytes,
      uncompressedBytes: member.reportedUncompressedBytes, sha256: sha(raw) });
  }
  const gameDb = parseFm2013GameDb(await extractFm2013Member(bytes, container, 'game_db.dat'));
  const identities = Object.fromEntries(Object.entries({
    player: gameDb.players.map(row => ({ uid: row.uid, rowId: row.rowId, name: row.displayName, clubUid: row.clubUid })),
    staff: gameDb.staff.map(row => ({ uid: row.uid, rowId: row.rowId, name: row.displayName, clubUid: row.clubUid })),
    club: gameDb.clubs.map(row => ({ uid: row.uid, rowId: row.rowId, name: row.fullName, clubUid: null })),
    team: gameDb.teams.map(row => ({ uid: row.uid, rowId: row.rowId, name: row.ownerClubName, clubUid: row.ownerClubUid })),
    stadium: gameDb.stadiums.map(row => ({ uid: row.uid, rowId: row.rowId, name: row.customName, clubUid: null })),
    nation: gameDb.nations.map(row => ({ uid: row.uid, rowId: row.rowId, name: row.fullName, clubUid: null })),
    competition: gameDb.competitions.map(row => ({ uid: row.uid, rowId: row.rowId, name: row.customName, clubUid: null }))
  }).map(([kind, rows]) => [kind, rows.sort((a, b) => a.uid - b.uid)]));
  const biography = row => ({ birthDate: row.birthDate, calendarAge: row.calendarAge, primaryNationUid: row.primaryNationUid });
  const contract = row => row.contract && ({
    weeklyWageGbp: row.contract.weeklyWageGbp, expiresAt: row.contract.expiresAt,
    joinedAt: row.contract.joinedAt, isLoan: row.contract.isLoan,
    jobType: row.contract.jobType, squadNumber: row.contract.squadNumber
  });
  const personDetails = {
    player: gameDb.players.map(row => ({
      identity: identities.player.find(identity => identity.uid === row.uid),
      ...biography(row), birthCityUid: row.birthCityUid, teamUid: row.teamUid, teamType: row.teamType,
      positionSummary: row.positionSummary, positions: row.positions, attributes: row.attributes,
      leftFoot: row.leftFoot, rightFoot: row.rightFoot, heightCm: row.heightCm, weightKg: row.weightKg,
      morale: row.morale, marketValueGbp: row.marketValueGbp, intCaps: row.intCaps, intGoals: row.intGoals,
      isLoanedIn: row.isLoanedIn, parentClubUid: row.parentClubUid, contract: contract(row),
      private: { actualCa: row.actualCa, potentialAbility: row.potentialAbility, homeReputation: row.homeReputation,
        currentReputation: row.currentReputation, worldReputation: row.worldReputation, hiddenPlaying: row.hiddenPlaying,
        personality: row.personality }
    })),
    staff: gameDb.staff.map(row => ({
      identity: identities.staff.find(identity => identity.uid === row.uid),
      ...biography(row), isHuman: row.isHuman, attributes: row.attributes,
      weeklyWageGbp: row.weeklyWageGbp, contractExpiresAt: row.contractExpiresAt, jobType: row.jobType,
      private: { staffCa: row.staffCa, staffPa: row.staffPa, homeReputation: row.homeReputation,
        currentReputation: row.currentReputation, worldReputation: row.worldReputation }
    }))
  };
  const organizationDetails = {
    club: gameDb.clubs.map(({ uid, rowId: _rowId, fullName: _fullName, ...facts }) => ({ identity: identities.club.find(row => row.uid === uid), ...facts })),
    team: gameDb.teams.map(({ uid, rowId: _rowId, ownerClubUid: _ownerClubUid, ownerClubName: _ownerClubName, ...facts }) => ({ identity: identities.team.find(row => row.uid === uid), ...facts })),
    stadium: gameDb.stadiums.map(({ uid, rowId: _rowId, customName: _customName, ...facts }) => ({ identity: identities.stadium.find(row => row.uid === uid), ...facts })),
    nation: gameDb.nations.map(({ uid, rowId: _rowId, fullName: _fullName, ...facts }) => ({ identity: identities.nation.find(row => row.uid === uid), ...facts })),
    competition: gameDb.competitions.map(({ uid, rowId: _rowId, customName: _customName, ...facts }) => ({ identity: identities.competition.find(row => row.uid === uid), ...facts }))
  };
  const database = { gameDbVersion: gameDb.gameDbVersion, headerGameDate: gameDb.headerGameDate, counts: gameDb.counts, checksumVerified: true };
  const summaryBytes = await extractFm2013Member(bytes, container, 'save_game_summary.dat');
  const summary = summaryBytes && parseSaveGameSummary(summaryBytes);
  await writeFile(join(directory, file), bytes, { flag: 'wx' });
  manifest.push({ file, sha256: sha(bytes), size: bytes.length, compressed: container.compressed, members, database, identities, personDetails, organizationDetails,
    summary: summary ? { databaseLabel: summary.dbString, gameVersion: summary.gameVersion, gameDate: summary.gameDate } : null });
}
await writeFile(join(directory, 'manifest.json'), JSON.stringify({
  fixtures: manifest, syntheticKey: Array.from(SYNTHETIC_TEST_HMAC_KEY)
}), { flag: 'wx' });
