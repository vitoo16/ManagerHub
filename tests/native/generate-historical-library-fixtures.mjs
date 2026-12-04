import './register-typescript.mjs';
import assert from 'node:assert/strict';
import { writeFile, readFile } from 'node:fs/promises';
import { createHash } from 'node:crypto';
import { join } from 'node:path';
import profile from '../../packages/domain/src/fm2013-live-profile.json' with { type: 'json' };
const { parseFm2013LiveCapture } = await import('../../packages/domain/src/live-snapshot.ts');
const { createHistoricalSnapshotRecord, isHistoricalSnapshotRecord, toHistoricalSnapshotSummary, alignEditorToSavedRealism } =
  await import('../../packages/domain/src/historical-live-snapshot.ts');
const root = process.argv[2];

const context = {
  snapshotId: 'snapshot-test',
  careerId: 'Synthetic career label',
  capturedAt: '2026-10-31T09:00:00.000Z',
  mode: 'editor'
};

function player(nativeId) {
  return {
    nativeId,
    firstName: 'Synthetic',
    lastName: 'Player ' + nativeId,
    attributeBytes: profile.attributes.map(() => 75),
    positionBytes: profile.positions.map(() => 0),
    birthDateBytes: [59, 0, 208, 7],
    primaryNation: { nativeId: 88, name: 'Synthetic Nation' },
    club: { nativeId: 77, name: 'Synthetic Club', relation: 'player_team_pointer' }
  };
}

function pass(nativeKind, records) {
  return {
    nativeKind,
    imageTypeMetadataVerified: true,
    coverage: {
      bytesScanned: 4096,
      matches: records.length,
      rejected: 0,
      duplicates: 0,
      faultCount: 0,
      stopReason: null,
      selectedMappingsExhausted: true,
      elapsedMs: 20
    },
    records
  };
}

function capture() {
  return {
    schema: profile.schema,
    profileVersion: profile.profileVersion,
    target: {
      pid: 101,
      arch: 'ia32',
      pointerSize: 4,
      imagePath: 'C:\\Games\\Football Manager 2013\\fm.exe',
      binarySha256: profile.binarySha256
    },
    gameDateBytes: [59, 0, 209, 7],
    passes: [pass('player', [player(42)]), pass('playerStaff', [player(43)])]
  };
}

const metadata = {
  fileName: 'synthetic-fm2013-capture.json',
  sourceSize: 4096,
  sourceSha256: 'a'.repeat(64),
  importedAt: '2026-10-31T09:05:00.000Z'
};

function makeRecord(mode = 'editor') {
  const parsed = parseFm2013LiveCapture(JSON.stringify(capture()), { ...context, mode });
  if (parsed.status === 'rejected') throw new Error(parsed.diagnostics.join(' '));
  return createHistoricalSnapshotRecord(parsed, metadata);
}


const editor = makeRecord('editor'), realism = makeRecord('realism');
assert.equal(editor.snapshot.players[0].attributes.passing.value, 15);
assert.equal(realism.snapshot.players[0].attributes.passing.value, null);
const changed = structuredClone(editor);
changed.id = 'later-import';
changed.fileName = 'renamed-capture.json';
changed.importedAt = '2026-11-01T09:05:00+07:00';
changed.snapshot.id = changed.id;
changed.snapshot.capturedAt = '2026-11-01T09:00:00Z';
changed.snapshot.players.forEach(p => { p.id = changed.id + ':' + p.nativeId; });
assert(isHistoricalSnapshotRecord(changed));
const aligned = alignEditorToSavedRealism(changed, realism);
assert.equal(JSON.stringify(aligned), JSON.stringify(editor));

const variants = [
  x => { x.snapshot.players[0].attributes.passing = editor.snapshot.players[0].attributes.passing; },
  x => { x.snapshot.players[0].primaryNation = editor.snapshot.players[0].primaryNation; },
  x => { x.snapshot.players[0].actualCa.value = 150; },
  x => { x.snapshot.players[0].calendarAge = editor.snapshot.players[0].calendarAge; },
  x => { x.snapshot.players[0].positions.goalkeeper.nativeCode = 'CF'; },
  x => { x.snapshot.players[0].contract.currency.missingReason = 'not_verified'; },
  x => { x.snapshot.sourceIdentity.runtimeImageBytesAuthenticated = true; },
  x => { x.snapshot.players[1] = x.snapshot.players[0]; },
  x => { x.snapshot.players[0].address = '0x1234'; },
  x => { x.snapshot.captureCoverage[0].matches = 10; },
  x => { x.snapshot.captureCoverage[0].selectedMappingsExhausted = false; },
  x => { x.importedAt = '2026-02-29T12:00:00Z'; },
  x => { x.fileName = '../capture.json'; },
  x => { x.snapshot.players[0].birthDate = editor.snapshot.players[0].birthDate; },
  x => { x.snapshot.players[0].positions.goalkeeper = editor.snapshot.players[0].positions.goalkeeper; },
  x => { x.snapshot.players[0].actualCa = editor.snapshot.players[0].actualCa; },
];
for (const [i, change] of variants.entries()) {
  const bad = structuredClone(realism); change(bad);
  assert(!isHistoricalSnapshotRecord(bad), 'mutation ' + i);
  await writeFile(join(root, 'invalid-' + i + '.json'), JSON.stringify(bad));
}
for (const [name, record] of Object.entries({ editor, realism, changed, aligned })) {
  await writeFile(join(root, name + '.json'), JSON.stringify(record));
  await writeFile(join(root, name + '-summary.json'), JSON.stringify(toHistoricalSnapshotSummary(record)));
}

const {portableHistoricalProjection,readHistoricalArchive,encodeHistoricalArchive}=await import('../../packages/domain/src/historical-archive.ts');
const r=await portableHistoricalProjection(JSON.stringify(realism),'realism',null);
const e=await portableHistoricalProjection(JSON.stringify(editor),'editor',r.binding.sha256);
for(const [mode,archive] of Object.entries({realism:r,editor:e})){
  assert.equal(archive.binding.sha256,createHash('sha256').update(archive.raw).digest('hex'));
  const encoded=encodeHistoricalArchive(archive);
  assert.deepEqual(await readHistoricalArchive(encoded,mode),archive);
  await writeFile(join(root,mode+'-archive.json'),encoded);
  await writeFile(join(root,mode+'-binding.json'),JSON.stringify(archive.binding));
  if(process.argv[3]==='verify'){
    const reopened=await readFile(join(root,mode+'-restored.json'),'utf8');
    assert.equal(reopened,archive.raw);
    assert.equal(encodeHistoricalArchive(await portableHistoricalProjection(reopened,mode,archive.binding.realismSha256)),encoded);
  }
}
if(process.argv[3]==='verify')console.log('Actual Rust restored exact mode-specific archive bytes and TypeScript re-export, independent SHA-256 and companion binding agree.');

// Explicitly pair different snapshot-local IDs and declared careers, not a
// same-UID identity join. Compare actual domain oracle numeric projections.
const { compareHistoricalObservations } = await import('../../packages/domain/src/historical-observation-comparison.ts');
const secondCapture = capture();
const secondPlayer = secondCapture.passes[1].records[0];
secondPlayer.attributeBytes[profile.attributes.findIndex(a=>a.key==='passing')] = 90;
secondPlayer.attributeBytes[profile.attributes.findIndex(a=>a.key==='finishing')] = 20;
secondPlayer.positionBytes[0] = 17;
delete secondCapture.passes[0].records[0].positionBytes;
const secondRecords = {};
for (const mode of ['realism','editor']) {
  const parsed = parseFm2013LiveCapture(JSON.stringify(secondCapture), {
    ...context, mode, snapshotId:'snapshot-second', careerId:'Other declared career', capturedAt:'2026-09-01T09:00:00Z'
  });
  assert.notEqual(parsed.status,'rejected');
  secondRecords[mode] = createHistoricalSnapshotRecord(parsed, {...metadata, fileName:'second-capture.json', sourceSha256:'b'.repeat(64)});
  assert(isHistoricalSnapshotRecord(secondRecords[mode]));
  const first = mode==='realism'?realism:editor;
  for (const uid of [42,43]) {
    const comparison = compareHistoricalObservations(first,secondRecords[mode],first.snapshot.players[0],secondRecords[mode].snapshot.players.find(p=>p.nativeId===uid));
    assert(comparison);
    const project = fields => fields.map(({key,label,first,second,difference})=>({key,label,first:first.value,second:second?.value??null,difference}));
    await writeFile(join(root,mode+'-comparison-'+uid+'.json'),JSON.stringify({attributes:project(comparison.attributes),positions:project(comparison.positions)}));
  }
}
const r2=await portableHistoricalProjection(JSON.stringify(secondRecords.realism),'realism',null);
const e2=await portableHistoricalProjection(JSON.stringify(secondRecords.editor),'editor',r2.binding.sha256);
for (const [mode,archive] of Object.entries({realism:r2,editor:e2})) {
  await writeFile(join(root,mode+'-second-archive.json'),encodeHistoricalArchive(archive));
}
