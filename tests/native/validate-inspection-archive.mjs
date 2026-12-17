import './register-typescript.mjs';
import assert from 'node:assert/strict';
import { readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { createHash } from 'node:crypto';
const { createInspectionArchive, readInspectionArchive, previewInspectionArchive, mergeInspectionArchive } =
  await import('../../packages/domain/src/inspection-archive.ts');

const [action,root]=process.argv.slice(2);
if(action==='generate'){
  const sha256='a'.repeat(64);
  const record={id:sha256,sha256,name:'Mùa giải 🎯.fm',importedAt:'2026-12-01T10:00:00.000Z',lastModified:0,
    size:512,signature:'02 01 61 66 65 2E',detectedFamily:'afe',edition:null,build:null,support:'signature_only',
    inspectionStatus:'inspected',warnings:['Provisional'],archiveIndex:{
      family:'fmf-index-candidate',evidence:'experimental',memberCount:2,directoryOffset:256,
      nestedGroups:[{name:'Tiếng Việt',memberCount:1}],members:[
        {filename:'game_info.dat',offset:0,storedBytes:64,reportedUncompressedBytes:64},
        {filename:'human.dat',offset:64,storedBytes:64,reportedUncompressedBytes:64}
      ]}};
  const second={...record,id:'legacy-unhashed-id',sha256:null,name:'legacy.fm',archiveIndex:null};
  const archive=await createInspectionArchive([record,second]);
  const parsed=await readInspectionArchive(archive);
  assert.equal(parsed.archive.sha256,createHash('sha256').update(JSON.stringify(parsed.records)).digest('hex'));
  await writeFile(join(root,'archive.json'),archive);
}else if(action==='verify'){
  const source=await readInspectionArchive(await readFile(join(root,'archive.json'),'utf8'));
  const result=JSON.parse(await readFile(join(root,'snapshot.json'),'utf8'));
  assert.deepEqual(result.records,mergeInspectionArchive(previewInspectionArchive(source,[]),[]));
  const roundtrip=await readInspectionArchive(await createInspectionArchive(result.records));
  assert.deepEqual(roundtrip.records,source.records);
  assert.equal(roundtrip.archive.sha256,source.archive.sha256);
  const nativeArchive=await readInspectionArchive(await readFile(join(root,'native-archive.json'),'utf8'));
  assert.deepEqual(nativeArchive.records,source.records);
  console.log('Browser archive accepted by actual Rust store; Rust readback matches TypeScript archive records and SHA-256.');
}else throw new Error('Unknown archive oracle action');
