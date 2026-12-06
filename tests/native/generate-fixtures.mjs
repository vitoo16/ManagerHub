import './register-typescript.mjs';
import { createHash } from 'node:crypto';
import { join } from 'node:path';
import { deflateSync, inflateSync } from 'node:zlib';
import { writeFile } from 'node:fs/promises';

const { buildSyntheticFm2013Save, SYNTHETIC_TEST_HMAC_KEY } =
  await import('../../packages/domain/src/fm2013-offline/synthetic.ts');
const { parseFm2013Container, extractFm2013Member, parseSaveGameSummary, parseHumansMember, mergeHumanManagers } =
  await import('../../packages/domain/src/fm2013-offline/afe-container.ts');
const { parseFm2013GameDb } = await import('../../packages/domain/src/fm2013-offline/game-db-parser.ts');
const { OBSERVED_FM2013_GAME_DB_VERSIONS } = await import('../../packages/domain/src/fm2013-offline/types.ts');
const { SAVE_COMPATIBILITY_PROFILES } = await import('../../packages/domain/src/save-compatibility.ts');

const { buildSyntheticFm2013LangDb, parseFm2013LangDb, applyLangDbToSaveDatabase } =
  await import('../../packages/domain/src/fm2013-offline/lang-db.ts');
const { EMPTY_SAVE_DRAFT_OVERLAY, buildPlayerPresetPatch, buildClubSquadPresetOverlay,
  normalizeOverlayAgainstDatabase, summarizeDraftChanges } =
  await import('../../packages/domain/src/fm2013-offline/editor-transactions.ts');
const { default: presets } = await import('../../packages/domain/src/fm2013-draft-presets.json', { with: { type: 'json' } });
const { abilitySnapshot } = await import('./ability-oracle.mjs');
const { optimizeSquad, declaredPositions } = await import('../../packages/domain/src/squad-optimizer.ts');
const { analyzeRoles, scoreRole, ROLE_PROFILES } = await import('../../packages/domain/src/player-analysis.ts');
const { assessSquadContribution } = await import('../../packages/domain/src/recruitment-preview.ts');
const { assessScoutClubScenario } = await import('../../packages/domain/src/scout-club-scenario.ts');
const { compareScoutCandidatesForSlot } = await import('../../packages/domain/src/scout-slot-need.ts');
const { buildClubContractRunway, buildYouthPipeline, evaluateTransferAssumptions, compareTransferLineup } = await import('../../packages/domain/src/club-planning.ts');
const { buildClubContinuity } = await import('../../packages/domain/src/club-continuity.ts');
const {buildStaffBriefing}=await import('../../packages/domain/src/staff-briefing.ts');
const {defaultTacticalScenario}=await import('../../packages/domain/src/tactical-state.ts');
const {buildTrainingFocus}=await import('../../packages/domain/src/training-focus.ts');
const {buildMatchReviewContext}=await import('../../packages/domain/src/match-review.ts');
const { buildMatchdayContingency, buildLeadershipCandidates, searchOpponentClubs } = await import('../../packages/domain/src/matchday.ts');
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
cases.push({ file: 'without-humans.fm', spec: { humanRowIds: null } });
cases.push({ file: 'unresolved-humans.fm', spec: { humanRowIds: [-1, 123456789] } });
for (const gameDbVersion of OBSERVED_FM2013_GAME_DB_VERSIONS) {
  for (const compressed of [false, true]) cases.push({
    file: `schema-${gameDbVersion.toString(16)}-${compressed ? 'compressed' : 'plain'}.fm`,
    spec: { gameDbVersion, compressed }
  });
}
cases.push({ file: 'person-boundaries.fm', spec: {
  staffDataBytes: [Uint8Array.from({ length: 41 }, (_, i) => (i * 17 + 193) % 256), null],
  players: [
  { uid: 321001, firstName: '', lastName: '', fullName: '', commonName: '  ', birthDoy: -1, birthYear: 1990, nationRow: -1, clubRow: -1,
    ca: 0, pa: -9, rep: 0, wageGbp: 0, marketValueGbp: -1, heightCm: 119, weightKg: 141,
    squadNumber: 255, positions: { DC: 14, DL: 14 }, baseAttr: 1, hiddenBase: 20, personality: null },
  { uid: 321002, firstName: 'Lê', lastName: 'Boundary', fullName: 'Lê Phạm Boundary', commonName: '  Lê B.  ', loanFromClubRow: 1, birthDoy: 59, birthYear: 1992, nationRow: 1, clubRow: 0,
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
// Larger selected roster + a capped outside search, missing wages and all finance types.
cases.push({ file: 'club-planning-boundaries.fm', spec: {
  gameDateDoy: 183, gameDateYear: 2016,
  clubs: ['full','basic','none'].map((financeType,i)=>({
    uid:9001+i,fullName:'Planning Club '+i,shortName:'Planning '+i,nationRow:i%2,yearFounded:1900,
    balanceGbp:i===1?-1000:20_000_000,transferBudgetGbp:10_000_000,weeklyWageBudgetGbp:900_000,
    financeType,reputation:7500
  })),
  players: Array.from({length:52},(_,i)=>({
    uid:40000+i,firstName:'Planning',lastName:String(i).padStart(2,'0'),
    birthDoy:100,birthYear:i===3?1990:1995+(i%3),nationRow:0,clubRow:i<20?0:i<50?1:2,
    ...(i===0?{loanFromClubRow:1}:{}),ca:130,pa:150,rep:5000,wageGbp:i===1?-1:10000,
    marketValueGbp:100000,heightCm:180,weightKg:75,squadNumber:1+i,
    positions:{[['GK','DL','DC','DC','DR','DM','MC','MC','AML','ST','AMR'][i%11]]:20},baseAttr:15
  }))
} });
// Two complete rosters and >24 other clubs, deliberately reversed UIDs to verify search ordering.
cases.push({file:'matchday-boundaries.fm',spec:{
  clubs:Array.from({length:30},(_,i)=>({uid:9030-i,fullName:'Matchday Club '+i,shortName:'Matchday '+i,
    nationRow:i%2,yearFounded:1900,balanceGbp:100000,transferBudgetGbp:100000,weeklyWageBudgetGbp:50000,reputation:5000})),
  players:Array.from({length:72},(_,i)=>{
    const positions=[{GK:20},{DL:20},{DC:20},{DC:20},{DR:20},{DM:20},{MC:20,AMC:20},{MC:20},{AML:20},{ST:20},{AMR:20}];
    return {uid:50000+i,firstName:'Matchday',lastName:String(i).padStart(2,'0'),birthDoy:100,birthYear:1990,
      nationRow:0,clubRow:i<22?0:i<44?1:i-42,ca:130,pa:150,rep:5000,wageGbp:10000,marketValueGbp:100000,
      heightCm:180,weightKg:75,squadNumber:1+i%22,positions:positions[i%11],baseAttr:i<11?17:i<22?14:16};
  })
}});
// Populate the skipped tables independently of the Rust reader and put English second.
function multiLanguageWithAllTables(first, english) {
  const u32 = value => { const bytes = Buffer.alloc(4); bytes.writeUInt32LE(value); return bytes; };
  const byte = value => Buffer.from([value]);
  const str = value => Buffer.concat([u32(value.length), Buffer.from(value + '\0', 'utf16le')]);
  const plain = str('Skipped name');
  const tagged = Buffer.concat([plain, byte(0)]);
  const list = Buffer.concat([byte(2), plain, plain]);
  const record = (...fields) => Buffer.concat([u32(1), u32(123), ...fields]);
  const raw = inflateSync(english.subarray(18));
  // Retained fixture tables have variable length; scan their known counts/strings for boundaries.
  let cursor = 0;
  const take = bytes => { const start = cursor; cursor += bytes; return raw.subarray(start, cursor); };
  const count = () => take(4).readUInt32LE();
  const skipString = () => { const length = count(); if (length > 0) take(2 * length + 2); };
  const retained = table => {
    const start = cursor;
    const rows = count();
    for (let i = 0; i < rows; i++) {
      take(4); skipString(); take(1);
      if (table !== 6) { skipString(); take(1); }
      if (table === 8) skipString();
    }
    return raw.subarray(start, cursor);
  };
  const city = retained(0);
  take(5 * 4);
  const stadium = retained(6);
  take(4);
  const competition = retained(8);
  const block = deflateSync(Buffer.concat([
    city, record(tagged, tagged, tagged, tagged, plain),
    record(tagged, plain, plain, tagged, tagged, list),
    record(tagged, tagged), record(tagged, tagged, plain, plain, list),
    record(tagged, tagged), stadium, record(tagged, tagged, tagged), competition,
    record(plain, list), record(byte(0), list, byte(0), list), record(tagged),
    record(tagged, tagged), record(plain, plain, plain, plain, u32(0)), record(tagged)
  ]));
  const other = first.subarray(18);
  return Buffer.concat([english.subarray(0, 9), byte(2), u32(7), u32(17),
    u32(8), u32(17 + other.length), other, block]);
}

const manifest = [];
const languageCases = [];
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
  const biography = row => ({ personTag: row.personTag, firstName: row.firstName, lastName: row.lastName,
    commonName: row.commonName, clubName: row.clubName, birthDate: row.birthDate, calendarAge: row.calendarAge,
    primaryNationUid: row.primaryNationUid, primaryNationName: row.primaryNationName });
  const personDetails = {
    player: gameDb.players.map(row => ({
      identity: identities.player.find(identity => identity.uid === row.uid),
      ...biography(row), fullName: row.fullName, clubShortName: row.clubShortName, parentClubName: row.parentClubName, birthCityUid: row.birthCityUid, birthCityName: row.birthCityName ?? null, teamUid: row.teamUid, teamType: row.teamType,
      positionSummary: row.positionSummary, positions: row.positions, attributes: row.attributes,
      leftFoot: row.leftFoot, rightFoot: row.rightFoot, heightCm: row.heightCm, weightKg: row.weightKg,
      morale: row.morale, marketValueGbp: row.marketValueGbp, intCaps: row.intCaps, intGoals: row.intGoals,
      isLoanedIn: row.isLoanedIn, parentClubUid: row.parentClubUid, contract: row.contract,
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
  const personListCommon = (row, identity) => ({
    identity, calendarAge: row.calendarAge, primaryNationUid: row.primaryNationUid, primaryNationName: row.primaryNationName,
    clubName: row.clubShortName ?? row.clubName, weeklyWageGbp: row.weeklyWageGbp ?? row.contract?.weeklyWageGbp ?? null,
    contractExpiresAt: row.contractExpiresAt ?? row.contract?.expiresAt ?? null
  });
  const personLists = {
    player: gameDb.players.map(row => ({
      ...personListCommon(row, identities.player.find(identity => identity.uid === row.uid)), personKind: 'player',
      positionSummary: row.positionSummary, marketValueGbp: row.marketValueGbp, isLoanedIn: row.isLoanedIn,
      parentClubUid: row.parentClubUid, parentClubName: row.parentClubName, squadNumber: row.squadNumber
    })).sort((a, b) => a.identity.uid - b.identity.uid),
    staff: gameDb.staff.map(row => ({
      ...personListCommon(row, identities.staff.find(identity => identity.uid === row.uid)), personKind: 'staff',
      isHuman: row.isHuman, jobType: row.jobType
    })).sort((a, b) => a.identity.uid - b.identity.uid)
  };
  const organizationDetails = {
    club: gameDb.clubs.map(({ uid, rowId: _rowId, fullName: _fullName, ...facts }) => ({ identity: identities.club.find(row => row.uid === uid), ...facts, cityName: facts.cityName ?? null })),
    team: gameDb.teams.map(({ uid, rowId: _rowId, ownerClubUid: _ownerClubUid, ownerClubName: _ownerClubName, ...facts }) => ({ identity: identities.team.find(row => row.uid === uid), ...facts })),
    stadium: gameDb.stadiums.map(({ uid, rowId: _rowId, customName: _customName, ...facts }) => ({ identity: identities.stadium.find(row => row.uid === uid), ...facts, cityName: facts.cityName ?? null })),
    nation: gameDb.nations.map(({ uid, rowId: _rowId, fullName: _fullName, ...facts }) => ({ identity: identities.nation.find(row => row.uid === uid), ...facts })),
    competition: gameDb.competitions.map(({ uid, rowId: _rowId, customName: _customName, ...facts }) => ({ identity: identities.competition.find(row => row.uid === uid), ...facts, shortName: facts.shortName ?? null }))
  };
  const database = { gameDbVersion: gameDb.gameDbVersion, headerGameDate: gameDb.headerGameDate, counts: gameDb.counts, checksumVerified: true };
  const summaryBytes = await extractFm2013Member(bytes, container, 'save_game_summary.dat');
  const summary = summaryBytes && parseSaveGameSummary(summaryBytes);
  const humanBytes = await extractFm2013Member(bytes, container, 'humans.dat');
  const managedHumans = mergeHumanManagers(summary?.humans ?? [], humanBytes ? parseHumansMember(humanBytes) : [],
    rowId => gameDb.staffByRowId.get(rowId) ?? null);
  if (file === 'organization-boundaries.fm') {
    const other = await buildSyntheticFm2013LangDb({ cities: [[500, 'Wrong language']], stadiums: [], competitions: [] });
    for (const [languageFile, spec] of [
      ['language.dat', { cities: [[500, 'Thành phố A'], [501, 'Harborport']],
        stadiums: [[8000, 'Sân A'], [8001, 'Must not overwrite'], [8002, 'Sân C']],
        competitions: [[7001, 'Liga', 'LGA']] }],
      ['language-replacement.dat', { cities: [[501, 'New Harbor']], stadiums: [[8002, 'New Stadium']], competitions: [] }]
    ]) {
      const single = await buildSyntheticFm2013LangDb(spec);
      const language = languageFile === 'language.dat' ? multiLanguageWithAllTables(other, single) : single;
      const lookup = await parseFm2013LangDb(language);
      const enriched = applyLangDbToSaveDatabase({ ...gameDb, source: {} }, lookup);
      const fields = {
        player: enriched.players.map(row => ({ uid: row.uid, birthCityName: row.birthCityName ?? null })),
        club: enriched.clubs.map(row => ({ uid: row.uid, cityName: row.cityName ?? null })),
        stadium: enriched.stadiums.map(row => ({ uid: row.uid, name: row.customName, cityName: row.cityName ?? null, nameProvenance: row.nameProvenance })),
        competition: enriched.competitions.map(row => ({ uid: row.uid, name: row.customName, shortName: row.shortName ?? null, nameProvenance: row.nameProvenance }))
      };
      await writeFile(join(directory, languageFile), language, { flag: 'wx' });
      languageCases.push({ file: languageFile, sha256: sha(language), size: language.length, fields });
    }
  }
  const baseDb = { ...gameDb, source: { gameDate: summary?.gameDate ?? gameDb.headerGameDate } };
  const batchPresets = Object.entries(presets).flatMap(([preset, spec]) =>
    (spec.target === 'player' ? gameDb.players : gameDb.clubs).map(row => {
      const kind = spec.target === 'player' ? 'player' : 'club';
      const overlay = kind === 'player'
        ? { ...EMPTY_SAVE_DRAFT_OVERLAY, players: { [row.uid]: buildPlayerPresetPatch(row, preset, baseDb.source.gameDate) } }
        : buildClubSquadPresetOverlay(baseDb, EMPTY_SAVE_DRAFT_OVERLAY, row.uid, preset);
      const changes = summarizeDraftChanges(baseDb, normalizeOverlayAgainstDatabase(baseDb, overlay))
        .map(({ entityKind: kind, uid, field, before, after }) => ({ kind, uid, field, before, after }));
      return { kind, uid: row.uid, preset, changes };
    }));
  const abilityBudgets = gameDb.players.map(row => ({ uid: row.uid, expected: abilitySnapshot(row, summary?.gameVersion?.trim() || null) }));
  await writeFile(join(directory, file), bytes, { flag: 'wx' });
  const squadScopes = [null, ...gameDb.clubs.filter(c=>c.playerCount>0).map(c=>c.uid)].map(clubUid=>{
    const players = gameDb.players.filter(p=>clubUid===null || p.clubUid===clubUid).map(p=>({
      id:sha(bytes).slice(0,12)+':'+p.uid,name:p.displayName,position:p.positionSummary,attributes:p.attributes
    }));
    return {clubUid,total:players.length,unknownPositions:players.filter(p=>declaredPositions(p.position).size===0).length,
      solutions:['4-3-3','4-2-3-1'].map(formation=>optimizeSquad(players,formation))};
  });
  const scoutRoster=gameDb.players.map(p=>({
    id:sha(bytes).slice(0,12)+':'+p.uid,name:p.displayName,position:p.positionSummary,attributes:p.attributes,
    club:p.clubUid===null?null:String(p.clubUid),actualClub:p.clubShortName??p.clubName,clubUid:p.clubUid,age:p.calendarAge,nativeId:p.uid,birthDate:p.birthDate,
    contractExpiresAt:p.contract?.expiresAt??null,weeklyWageGbp:p.contract?.weeklyWageGbp??null,isLoanedIn:p.isLoanedIn
  }));
  const scoutPlayer=p=>({id:p.id,name:p.name,position:p.position,club:p.actualClub,clubUid:p.clubUid,age:p.age});
  const ids=scoutRoster.slice(0,50).map(p=>p.id);
  const role=ROLE_PROFILES.find(r=>r.id==='advanced-forward');
  const referenceId=scoutRoster.at(-1)?.id??null;
  const scoutCases=[
    {request:{kind:'shortlist',ids},expected:{rows:scoutRoster.slice(0,50).map(p=>{
      const best=analyzeRoles(p).find(r=>r.score!==null);
      return {player:scoutPlayer(p),bestRole:best?{id:best.id,score:best.score,coverage:best.coverage}:null};
    })}},
    {request:{kind:'roles',ids,roleId:role.id,referenceId},expected:{
      rows:scoutRoster.slice(0,50).map(p=>({player:scoutPlayer(p),result:scoreRole(p,role)})).sort((a,b)=>(b.result.score??-1)-(a.result.score??-1)||b.result.coverage-a.result.coverage),
      reference:referenceId?{player:scoutPlayer(scoutRoster.at(-1)),result:scoreRole(scoutRoster.at(-1),role)}:null
    }}
  ];
  for(const formation of ['4-3-3','4-2-3-1']){
    for(const clubUid of [null,...gameDb.clubs.map(c=>c.uid)]){
      const pool=scoutRoster.filter(p=>clubUid===null||p.clubUid===clubUid);
      const first=pool[0]??scoutRoster[0];
      if(first)scoutCases.push({request:{kind:'contribution',playerId:first.id,clubUid,formation},
        expected:assessSquadContribution(pool,first.id,formation)});
      if(clubUid===null)continue;
      for(const candidate of [scoutRoster.find(p=>p.clubUid!==clubUid&&ids.includes(p.id)),pool.find(p=>ids.includes(p.id))].filter(Boolean)){
        const slotId='st';
        const slotNeed=compareScoutCandidatesForSlot(scoutRoster,String(clubUid),formation,slotId,ids,candidate.id);
        const candidates=slotNeed.candidates.map(row=>({...row,club:scoutRoster.find(p=>p.id===row.candidateId).actualClub}));
        scoutCases.push({request:{kind:'club',ids,clubUid,formation,slotId,candidateId:candidate.id},
          expected:{scenario:assessScoutClubScenario(scoutRoster,String(clubUid),candidate.id,formation),slotNeed:{...slotNeed,candidates}}});
      }
    }
  }
  const clubPlanningCases=[],matchdayCases=[];
  const financeKeys=['financeType','balanceGbp','transferBudgetGbp','transferBudgetSeasonGbp','weeklyWageBillGbp','weeklyWageBudgetGbp'];
  for(const club of gameDb.clubs.filter(c=>c.playerCount>0)){
    const report=buildClubContractRunway(gameDb.players,club.uid,summary?.gameDate??gameDb.headerGameDate);
    const finance=Object.fromEntries(financeKeys.map(key=>[key,club[key]]));
    for(let offset=0;offset<report.rows.length;offset+=15){
      const weeks=offset===0?52:156;
      clubPlanningCases.push({clubUid:club.uid,request:{kind:'runway',offset,weeks},expected:{
        ...report,finance,total:report.rows.length,rows:report.rows.slice(offset,offset+15),
        flatWageCost:club.weeklyWageBillGbp===null?null:club.weeklyWageBillGbp*weeks
      }});
    }
    const roster=scoutRoster.filter(p=>p.clubUid===club.uid);
    for(const query of ['not-an-observed-club',...(file==='matchday-boundaries.fm'?['matchday']:gameDb.clubs.filter(c=>c.uid!==club.uid&&c.playerCount>0).map(c=>c.shortName.slice(0,Math.max(2,Math.min(5,c.shortName.length)))).filter(q=>q.length>=2))]){
      matchdayCases.push({clubUid:club.uid,request:{kind:'opponent_search',query},baseline:null,expected:searchOpponentClubs(gameDb.clubs,club.uid,query)});
    }
    for(const formation of ['4-3-3','4-2-3-1']){
      for(const other of gameDb.clubs.filter(c=>c.uid!==club.uid&&c.playerCount>0).slice(0,2)){
        const {uid,fullName,shortName,playerCount}=other;
        matchdayCases.push({clubUid:club.uid,request:{kind:'opponent',uid,formation},baseline:null,
          expected:{club:{uid,fullName,shortName,playerCount},solution:optimizeSquad(scoutRoster.filter(p=>p.clubUid===uid),formation)}});
      }
      for(const maxAge of [16,21,23]){
        const youth=buildYouthPipeline(roster,formation,maxAge);
        for(let offset=0;offset<Math.max(1,youth.rows.length);offset+=10){
          clubPlanningCases.push({clubUid:club.uid,request:{kind:'youth',formation,maxAge,offset},
            expected:{...youth,total:youth.rows.length,rows:youth.rows.slice(offset,offset+10)}});
        }
      }
      const plan={formation,lockedSlots:{},excludedPlayerIds:[]};
      const baseline=optimizeSquad(roster,formation,plan);
      const plans=[plan];
      if(baseline.complete){
        // Pin two current starters; prefer a loaned-in starter when present.
        const loan=baseline.lineup.find(row=>roster.find(p=>p.id===row.playerId)?.isLoanedIn);
        const pins=[loan??baseline.lineup[0],baseline.lineup.find(row=>row!==loan&&row!==baseline.lineup[0])].filter(Boolean);
        const bench=roster.find(p=>!baseline.lineup.some(row=>row.playerId===p.id));
        plans.push({...plan,lockedSlots:Object.fromEntries(pins.map(row=>[row.slot.id,row.playerId])),
          excludedPlayerIds:bench?[bench.id]:[]});
      }
      for(const config of plans){
        const current=optimizeSquad(roster,formation,config);
        matchdayCases.push({clubUid:club.uid,request:{kind:'leadership',plan:config},baseline:current,
          expected:buildLeadershipCandidates(roster,current)});
        for(const benchmark of [1,8,15,20]){
          matchdayCases.push({clubUid:club.uid,request:{kind:'training',plan:config,benchmark},baseline:current,
            expected:buildTrainingFocus(roster,current,benchmark)});
        }
        for(const active of ['A','B']){
          const dataset={source:'decoded_save',fileName:file,saveId:sha(bytes),clubFilterUid:club.uid,clubFilterName:club.shortName||club.fullName,
            saveEdition:'FM2013',saveBuild:summary?.gameVersion?.trim()||`game_db-0x${gameDb.gameDbVersion.toString(16)}`,
            saveGameDate:summary?.gameDate??gameDb.headerGameDate,saveVerification:'provisional',players:roster};
          matchdayCases.push({clubUid:club.uid,request:{kind:'review',plan:config,active},baseline:current,
            expected:buildMatchReviewContext(dataset,config,active,current)});
          const scenario=defaultTacticalScenario(formation);
          if(active==='B'){
            scenario.instructions={...scenario.instructions,defensiveLine:'high',pressing:'low'};
            scenario.placements={possession:{lb:{x:2,y:5},rb:{x:18,y:5}},
              defending:{lb:{x:2,y:15},rb:{x:18,y:15},lcb:{x:3,y:14},rcb:{x:17,y:14}}};
          }
          const database={...gameDb,source:{saveId:sha(bytes),gameDate:dataset.saveGameDate}};
          matchdayCases.push({clubUid:club.uid,request:{kind:'briefing',plan:config,active,scenario},baseline:current,
            expected:buildStaffBriefing(dataset,config,active,current,scenario,database)});
        }
        if(current.complete){
          for(const count of [1,2,3]){
            for(const strategy of ['preserve-slots','reorganize']){
              const absentIds=current.lineup.slice(0,count).map(row=>row.playerId);
              const expected=buildMatchdayContingency(roster,config,current,absentIds,strategy);
              if(expected)expected.releasedPins.sort();
              matchdayCases.push({clubUid:club.uid,request:{kind:'contingency',plan:config,absentIds,strategy},baseline:current,expected});
            }
          }
        }
        for(const criteria of [
          {years:1,maxAge:45,maximumWeeklyWageGbp:null,minimumAverageFit:60},
          {years:3,maxAge:30,maximumWeeklyWageGbp:10000,minimumAverageFit:75},
          {years:5,maxAge:18,maximumWeeklyWageGbp:0,minimumAverageFit:100}
        ]){
          const expected=buildClubContinuity(roster,config,optimizeSquad(roster,formation,config),
            summary?.gameDate??gameDb.headerGameDate,criteria);
          if(expected)expected.releasedPins.sort();
          clubPlanningCases.push({clubUid:club.uid,request:{kind:'continuity',plan:config,criteria},expected});
        }
      }
    }
    for(const decision of ['buy','sell','renew','loan','keep']){
      const eligible=gameDb.players.filter(p=>decision==='buy'?p.clubUid!==club.uid&&!p.isLoanedIn:p.clubUid===club.uid&&(decision==='keep'||!p.isLoanedIn));
      for(const chosen of [eligible[0], eligible.find(p=>p.isLoanedIn),eligible.find(p=>p.contract?.weeklyWageGbp==null)].filter(Boolean)){
        const query=String(chosen.uid);
        clubPlanningCases.push({clubUid:club.uid,request:{kind:'search',decision,query},expected:[{
          uid:chosen.uid,displayName:chosen.displayName,clubUid:chosen.clubUid,clubName:chosen.clubName,
          wage:chosen.contract?.weeklyWageGbp>=0?chosen.contract.weeklyWageGbp:null,isLoanedIn:chosen.isLoanedIn
        }]});
        for(const assumptions of [
          {decision,feeGbp:1_000_000,weeklyClubWageGbp:20_000,weeks:13},
          {decision,feeGbp:null,weeklyClubWageGbp:null,weeks:156}
        ]){
          const financial=evaluateTransferAssumptions(club,chosen,assumptions);
          if(!financial)continue;
          const formation=assumptions.weeks===13?'4-3-3':'4-2-3-1';
          clubPlanningCases.push({clubUid:club.uid,request:{kind:'transfer',uid:chosen.uid,formation,assumptions},expected:{
            financial,lineup:compareTransferLineup(scoutRoster.filter(p=>p.clubUid===club.uid),scoutRoster.find(p=>p.id.endsWith(':'+chosen.uid)),formation,decision)
          }});
        }
      }
    }
    if(file==='club-planning-boundaries.fm'){
      const decision='buy',query='planning';
      clubPlanningCases.push({clubUid:club.uid,request:{kind:'search',decision,query},expected:gameDb.players
        .filter(p=>p.clubUid!==club.uid&&!p.isLoanedIn).sort((a,b)=>a.uid-b.uid).slice(0,24).map(p=>({
          uid:p.uid,displayName:p.displayName,clubUid:p.clubUid,clubName:p.clubName,
          wage:p.contract?.weeklyWageGbp>=0?p.contract.weeklyWageGbp:null,isLoanedIn:p.isLoanedIn
        }))});
    }
  }
  // Independent opposition oracle: use the browser-decoded players and
  // canonical TypeScript optimizer, then pair the explicit mirrored slot IDs.
  const opponentMatchupCases = [];
  if (file === 'matchday-boundaries.fm') {
    const wide = ['acceleration','pace','dribbling','tackling','anticipation'];
    const central = ['heading','jumpingReach','strength','positioning','anticipation'];
    const middle = ['passing','firstTouch','technique','decisions','workRate'];
    const midfield = f => f==='4-3-3'?['lcm','cm','rcm']:['ldm','rdm','am'];
    const rosterFor = uid => scoutRoster.filter(p => p.clubUid === uid);
    const formations = ['4-3-3','4-2-3-1'];
    const mean = values => values.every(v => v !== null) ? values.reduce((total,v)=>total+v,0)/values.length : null;
    for (const clubUid of [9030,9029,9028]) for (const uid of [9030,9029,9028].filter(uid=>uid!==clubUid)) {
      const club = gameDb.clubs.find(c=>c.uid===uid);
      const roster = rosterFor(clubUid), other = rosterFor(uid);
      for (const ownFormation of formations) for (const formation of formations) {
        const unconstrained = {formation:ownFormation,lockedSlots:{},excludedPlayerIds:[]};
        const baseline = optimizeSquad(roster,ownFormation,unconstrained);
        const alternative = baseline.complete ? {...unconstrained,lockedSlots:{gk:baseline.lineup[0].playerId},
          excludedPlayerIds:[baseline.lineup.at(-1).playerId]} : unconstrained;
        for (const [active,plan] of [['A',unconstrained],['B',alternative]]) {
          const own = optimizeSquad(roster,ownFormation,plan);
          const solution = optimizeSquad(other,formation);
          const lanes = own.complete && solution.complete ? [
            ['own-left-attack',['lw'],['rb'],wide], ['own-right-attack',['rw'],['lb'],wide],
            ['own-central-attack',['st'],['lcb','rcb'],central],
            ['midfield',midfield(ownFormation),midfield(formation),middle],
            ['opponent-left-attack',['rb'],['lw'],wide], ['opponent-right-attack',['lb'],['rw'],wide],
            ['opponent-central-attack',['lcb','rcb'],['st'],central]
          ].map(([lane,ownSlots,opponentSlots,keys])=>{
            const values = (team,xi,slots,key) => slots.map(slot=>{
              const value = team.find(p=>p.id===xi.lineup.find(a=>a.slot.id===slot).playerId).attributes[key];
              return Number.isInteger(value)&&value>=1&&value<=20?value:null;
            });
            const attributes = keys.map(key=>{
              const a = values(roster,own,ownSlots,key), b = values(other,solution,opponentSlots,key);
              const ownMean = mean(a), opponentMean = mean(b);
              return {key,own:a,opponent:b,ownMean,opponentMean,difference:ownMean===null||opponentMean===null?null:ownMean-opponentMean};
            });
            return {lane,ownSlots,opponentSlots,attributes};
          }) : null;
          const {fullName,shortName,playerCount} = club;
          opponentMatchupCases.push({clubUid,request:{kind:'opponent_matchups',uid,formation,plan,active},
            expected:{active,own,opposition:{club:{uid,fullName,shortName,playerCount},solution},lanes}});
        }
      }
    }
  }
  manifest.push({ file, sha256: sha(bytes), size: bytes.length, compressed: container.compressed, members, database, identities, personDetails, personLists, organizationDetails, managedHumans, batchPresets, abilityBudgets, squadScopes, scoutCases, clubPlanningCases, matchdayCases, opponentMatchupCases,
    summary: summary ? { databaseLabel: summary.dbString, gameVersion: summary.gameVersion, gameDate: summary.gameDate } : null });
}
await writeFile(join(directory, 'manifest.json'), JSON.stringify({
  fixtures: manifest, languageCases, syntheticKey: Array.from(SYNTHETIC_TEST_HMAC_KEY)
}), { flag: 'wx' });
