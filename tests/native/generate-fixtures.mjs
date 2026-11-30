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
  const database = { gameDbVersion: gameDb.gameDbVersion, headerGameDate: gameDb.headerGameDate, counts: gameDb.counts, checksumVerified: true };
  const summaryBytes = await extractFm2013Member(bytes, container, 'save_game_summary.dat');
  const summary = summaryBytes && parseSaveGameSummary(summaryBytes);
  await writeFile(join(directory, file), bytes, { flag: 'wx' });
  manifest.push({ file, sha256: sha(bytes), size: bytes.length, compressed: container.compressed, members, database, identities,
    summary: summary ? { databaseLabel: summary.dbString, gameVersion: summary.gameVersion, gameDate: summary.gameDate } : null });
}
await writeFile(join(directory, 'manifest.json'), JSON.stringify({
  fixtures: manifest, syntheticKey: Array.from(SYNTHETIC_TEST_HMAC_KEY)
}), { flag: 'wx' });
