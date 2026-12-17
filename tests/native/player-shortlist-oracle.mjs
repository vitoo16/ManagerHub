import './register-typescript.mjs';
import assert from 'node:assert/strict';
import { readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
const { parsePlayerExport, ATTRIBUTE_LABELS } = await import('../../packages/domain/src/player-import.ts');
const { makeSavedPlayerExport } = await import('../../packages/domain/src/player-library.ts');
const { portablePlayerRecordFromValue, encodePlayerArchive } = await import('../../packages/domain/src/player-archive.ts');
const { createSavedScoutShortlist, createScoutShortlistCsv, restoreSavedScoutShortlist } = await import('../../packages/domain/src/scout-shortlist.ts');
const { createUserArtifactArchive, decodeUserArtifactArchive } = await import('../../packages/domain/src/user-artifact-archive.ts');
const { scoreRole, ROLE_PROFILES } = await import('../../packages/domain/src/player-analysis.ts');

const [action, root] = process.argv.slice(2);
const date = '2026-12-05T08:00:00.000Z';
const read = name => readFile(join(root, name), 'utf8');
const write = (name, data) => writeFile(join(root, name), data);
const labels = Object.values(ATTRIBUTE_LABELS).reverse();
const csv = ['Name,Position,Age,Club,' + labels.join(','),
  ...Array.from({length: 53}, (_, i) => [i===0?'=Nguyễn Văn A':`Player ${i}`, 'ST', 22, 'Harbor City',
    ...labels.map((_, j) => i===1 ? '-' : (i+j)%20+1)].join(','))].join('\n');
const dataset = parsePlayerExport(csv, 'shortlist.csv', date);
const ids = [dataset.players[1].id, dataset.players[0].id, dataset.players[2].id];
const reference = dataset.players[3];
const raw = JSON.stringify(await createSavedScoutShortlist(dataset, ids, date));
if (action === 'generate') {
  for (const [name, data] of [['roster',dataset], ['other',parsePlayerExport(csv,'other.csv',date)]]) {
    await write(name+'.json', encodePlayerArchive(await portablePlayerRecordFromValue(makeSavedPlayerExport(data, name, date))));
  }
  await write('shortlist.csv',csv);
  await write('expected.json',raw);
  await write('browser-backup.json',await createUserArtifactArchive('scout_shortlist',raw));
  await write('expected-csv.txt',createScoutShortlistCsv(dataset,ids));
  await write('ids.json',JSON.stringify(dataset.players.map(p=>p.id)));
} else if (action === 'verify') {
  const saved = await read('native-saved.json');
  assert.equal(saved,raw);
  assert.deepEqual((await restoreSavedScoutShortlist(saved,dataset)).playerIds,ids);
  assert.equal(await read('native.csv'),createScoutShortlistCsv(dataset,ids));
  assert.equal(await read('native-backup.json'),await createUserArtifactArchive('scout_shortlist',raw));
  assert.equal((await decodeUserArtifactArchive(await read('native-backup.json'),'scout_shortlist')).raw,raw);
  const result = JSON.parse(await read('comparison.json'));
  const profile = ROLE_PROFILES.find(r=>r.id==='advanced-forward');
  const expected = ids.map(id=>({id,fit:scoreRole(dataset.players.find(p=>p.id===id),profile)}))
    .sort((a,b)=>(b.fit.score??-1)-(a.fit.score??-1)||b.fit.coverage-a.fit.coverage);
  const verify = (a,b) => { assert.equal(a.id,b.id); assert(Math.abs(a.fit.coverage-b.fit.coverage)<1e-12);
    assert.deepEqual({...a.fit,coverage:b.fit.coverage},b.fit); };
  assert.equal(result.rows.length,expected.length);
  result.rows.forEach((r,i)=>verify(r,expected[i]));
  verify(result.reference,{id:reference.id,fit:scoreRole(reference,profile)});
  console.log('Imported shortlist native/TypeScript exact roster hash, record, CSV, backup and comparison parity.');
} else throw new Error('unknown action');
