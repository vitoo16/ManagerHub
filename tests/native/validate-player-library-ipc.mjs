import './register-typescript.mjs';
import assert from 'node:assert/strict';
import { readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
const { ATTRIBUTE_LABELS, parsePlayerExport }=await import('../../packages/domain/src/player-import.ts');
const { isNativePlayerExport, makeSavedPlayerExport, summarizeSavedExport }=await import('../../packages/domain/src/player-library.ts');
const { squadDatasetSha256 }=await import('../../packages/domain/src/squad-plan-library.ts');

const { portablePlayerRecordFromValue, encodePlayerArchive, readPlayerArchive }=await import('../../packages/domain/src/player-archive.ts');

const [action,root]=process.argv.slice(2);
const date='2026-12-01T12:00:00.000Z';
if(action==='generate'){
  const labels=Object.values(ATTRIBUTE_LABELS).reverse();
  const csv=['Name,Position,Age,Club,Nationality,'+labels.join(','),
    'Nguyễn Văn A,ST,22,Harbor City,Vietnam,'+labels.map((_,i)=>i%20+1).join(','),
    'Second Player,MC,25,Harbor City,Vietnam,'+labels.map((_,i)=>i%3===0?'-':'12').join(',')].join('\n');
  const record=makeSavedPlayerExport(parsePlayerExport(csv,'career scout.csv',date),'legacy-uuid',date);
  assert(isNativePlayerExport(record));assert.equal(record.dataset.attributeColumns.length,labels.length);
  await writeFile(join(root,'original.json'),JSON.stringify(record));
  await writeFile(join(root,'summary.json'),JSON.stringify(summarizeSavedExport(record)));
  const archive=await portablePlayerRecordFromValue(record);
  await writeFile(join(root,'archive.json'),encodePlayerArchive(archive));
  await writeFile(join(root,'archive-sha.txt'),archive.sha256);
}else if(action==='verify-role-analysis'){
  const { analyzeRoles, ROLE_PROFILES, scoreRole } = await import('../../packages/domain/src/player-analysis.ts');
  const { dataset } = JSON.parse(await readFile(join(root,'original.json'),'utf8'));
  const actual = JSON.parse(await readFile(join(root,'role-analysis.json'),'utf8'));
  const compareFit = (result, expected) => {
    assert.equal(result.score, expected.score);
    assert(Math.abs(result.coverage-expected.coverage)<1e-12);
  };
  assert.equal(actual.details.length, dataset.players.length);
  for (const player of dataset.players) {
    const expected = analyzeRoles(player);
    const result = actual.details.find(row => row.id === player.id).roles;
    assert.equal(result.length, expected.length);
    for (const [i, role] of expected.entries()) {
      compareFit(result[i],role);
      assert.deepEqual({...result[i],coverage:role.coverage},role);
    }
  }
  assert.equal(actual.rankings.length, ROLE_PROFILES.length);
  for (const profile of ROLE_PROFILES) {
    const expected = dataset.players.map(player => ({...scoreRole(player,profile),id:player.id}))
      .sort((a,b)=>(b.score??-1)-(a.score??-1)||b.coverage-a.coverage);
    const result = actual.rankings.find(row => row.role===profile.id).rows;
    assert.equal(result.length, expected.length);
    for (const [i,row] of expected.entries()) {
      assert.equal(result[i].id,row.id);
      compareFit(result[i],row);
    }
  }
  console.log('Imported roster ranking and detailed score/evidence agree with the TypeScript role engine.');
}else if(action==='verify'){
  const original=await readFile(join(root,'original.json'),'utf8');
  const restored=await readFile(join(root,'restored.json'),'utf8');
  assert.equal(restored,original,'Rust must preserve JS object/property order for existing fingerprint');
  const a=JSON.parse(original),b=JSON.parse(restored);
  assert(isNativePlayerExport(b));
  assert.deepEqual(summarizeSavedExport(b),JSON.parse(await readFile(join(root,'summary.json'),'utf8')));
  assert.equal(await squadDatasetSha256(a.dataset),await squadDatasetSha256(b.dataset));
  const catalogue=JSON.parse(await readFile(join(root,'snapshot.json'),'utf8'));
  assert.deepEqual(catalogue.items,[summarizeSavedExport(b)]);assert.deepEqual(catalogue.pending,[]);
  const archive=await readPlayerArchive(await readFile(join(root,'archive.json'),'utf8'));
  assert.equal(archive.raw,restored);
  assert.equal(encodePlayerArchive(await portablePlayerRecordFromValue(b)),encodePlayerArchive(archive));
  console.log('Actual Rust preserved all export attribute keys, exact bytes, summary and TypeScript roster SHA-256.');
}else throw new Error('Unknown player-library oracle action');
