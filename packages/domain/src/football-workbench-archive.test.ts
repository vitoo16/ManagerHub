import { describe, expect, it } from 'vitest';
import { createWorkbenchArchive, previewWorkbenchArchive, previewLegacyWorkbenchArchive, workbenchArchiveStorage, MAX_WORKBENCH_ARCHIVE_BYTES } from './football-workbench-archive';
import { encodeFootballWorkbench, makeWorkbenchRecord, restoreWorkbenchRecord, type FootballWorkbenchBinding } from './football-workbench-library';
import { localContentSha256 } from './local-content-hash';

const binding: FootballWorkbenchBinding = {scope:'a'.repeat(64),revision:'b'.repeat(64),starterIds:new Set(['p1']),leaderIds:new Set(['p1'])};
const older = {...binding,revision:'c'.repeat(64)};
const date = '2026-12-03T00:00:00.000Z';
const training = (id: string, value: number, scope = binding) => makeWorkbenchRecord('training',scope,value,id,date);
const encode = (records: ReturnType<typeof training>[]) => encodeFootballWorkbench(records,'training',binding);
const archive = (records: ReturnType<typeof training>[]) => createWorkbenchArchive(encode(records),'native','training',binding);

describe('workbench backup archives',()=>{
  it('previews append-only merge, identical records and stale revisions without rebinding',async()=>{
    const one=training('one',14), two=training('two',17,older), three=training('three',11);
    const raw=await archive([one,two]);
    expect(JSON.parse(raw)).toMatchObject({schema:'managerhub.football-workbench-archive.v1',storage:'native',kind:'training',raw:encode([one,two])});
    const preview=await previewWorkbenchArchive(raw,'native','training',binding,[three,one]);
    expect(preview).toMatchObject({additions:[two],duplicates:1,conflicts:0,stale:1,exceedsCapacity:false,merged:[three,one,two]});
    expect(()=>restoreWorkbenchRecord(preview.merged[2]!,'training',binding)).toThrow('stale_workbench_record');
  });
  it('refuses to import another scheme, scope, kind, mutated digest or unexpected fields',async()=>{
    const raw=await archive([training('one',14)]);
    await expect(previewWorkbenchArchive(raw,'browser','training',binding,[])).rejects.toThrow();
    await expect(previewWorkbenchArchive(raw,'native','training',{...binding,scope:'c'.repeat(64)},[])).rejects.toThrow();
    await expect(previewWorkbenchArchive(raw,'native','leadership',binding,[])).rejects.toThrow();
    await expect(previewWorkbenchArchive(raw.replace('14','15'),'native','training',binding,[])).rejects.toThrow();
    await expect(previewWorkbenchArchive(JSON.stringify({...JSON.parse(raw),extra:true}),'native','training',binding,[])).rejects.toThrow();
    await expect(previewWorkbenchArchive('a'.repeat(MAX_WORKBENCH_ARCHIVE_BYTES+1),'native','training',binding,[])).rejects.toThrow();
  });
  it('copies only exact legacy revisions with IDs, values and timestamps intact',async()=>{
    const legacy={...binding,scope:'d'.repeat(64),revision:'e'.repeat(64)};
    const current=training('old-current',14,legacy), stale=training('old-stale',17,{...legacy,revision:'f'.repeat(64)});
    const raw=await createWorkbenchArchive(encodeFootballWorkbench([stale,current],'training',legacy),'browser','training',legacy);
    const rebound=training('old-current',14);
    expect(workbenchArchiveStorage(raw)).toBe('browser');
    expect(await previewLegacyWorkbenchArchive(raw,'training',legacy,binding,[])).toMatchObject({additions:[rebound],skipped:1,stale:0,duplicates:0,conflicts:0});
    expect(await previewLegacyWorkbenchArchive(raw,'training',legacy,binding,[rebound])).toMatchObject({additions:[],skipped:1,duplicates:1});
    expect(await previewLegacyWorkbenchArchive(raw,'training',legacy,binding,[training('old-current',15)])).toMatchObject({conflicts:1,skipped:1});
    expect(await previewLegacyWorkbenchArchive(raw,'training',{...legacy,revision:'a'.repeat(64)},binding,[])).toMatchObject({additions:[],skipped:2});
    await expect(previewLegacyWorkbenchArchive(raw,'training',{...legacy,scope:'a'.repeat(64)},binding,[])).rejects.toThrow();
    await expect(previewLegacyWorkbenchArchive(raw,'leadership',legacy,binding,[])).rejects.toThrow();
    await expect(previewLegacyWorkbenchArchive(raw.replace('"sha256":"','"sha256":"0'),'training',legacy,binding,[])).rejects.toThrow();
  });
  it('blocks conflicts and capacity without dropping existing or incoming records',async()=>{
    const records=Array.from({length:12},(_,i)=>training('r'+i,14));
    const raw=await archive([training('r0',15),training('new',16)]);
    expect(await previewWorkbenchArchive(raw,'native','training',binding,records)).toMatchObject({conflicts:1,exceedsCapacity:true,additions:[training('new',16)],merged:[...records,training('new',16)]});
  });
  it('rejects tampered payloads even with a matching hash and supports Browser archives',async()=>{
    const invalid=encode([training('one',14)]).replace('"value":14','"value":99');
    const schema='managerhub.football-workbench-archive.v1';
    const raw=JSON.stringify({schema,storage:'browser',kind:'training',raw:invalid,sha256:await localContentSha256([schema,'browser','training',invalid],MAX_WORKBENCH_ARCHIVE_BYTES)});
    await expect(previewWorkbenchArchive(raw,'browser','training',binding,[])).rejects.toThrow();
    const good=await createWorkbenchArchive(encode([training('one',14)]),'browser','training',binding);
    expect(await previewWorkbenchArchive(good,'browser','training',binding,[])).toMatchObject({additions:[training('one',14)],duplicates:0,stale:0});
  });
});
