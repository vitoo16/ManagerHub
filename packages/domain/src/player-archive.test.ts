import { describe, expect, it } from 'vitest';
import { parsePlayerExport } from './player-import';
import { makeSavedPlayerExport, summarizeSavedExport } from './player-library';
import { squadDatasetSha256 } from './squad-plan-library';
import {
  assertPlayerArchiveAddition, encodePlayerArchive, MAX_PLAYER_ARCHIVE_BYTES, portablePlayerRecord,
  portablePlayerRecordFromValue, readPlayerArchive, verifyPortablePlayerRecord
} from './player-archive';
import { localTextSha256 } from './local-content-hash';

const date='2026-12-01T12:00:00.000Z';
const record=makeSavedPlayerExport(parsePlayerExport('Name,Position,Finishing,Passing\nNguyễn Văn A,ST,17,12','squad.csv',date),'legacy-id',date);

describe('portable player export archive',()=>{
  it('preserves exact bytes, ID, dates and dataset fingerprint',async()=>{
    const portable=await portablePlayerRecordFromValue(record);
    const read=await readPlayerArchive(encodePlayerArchive(portable));
    expect(read).toEqual(portable);
    expect(read.raw).toBe(JSON.stringify(record));
    const restored=await verifyPortablePlayerRecord(read);
    expect(restored).toEqual(record);
    expect(await squadDatasetSha256(restored.dataset)).toBe(await squadDatasetSha256(record.dataset));
  });

  it('rejects unsupported versions, damaged hashes, duplicate keys and hidden fields',async()=>{
    const raw=encodePlayerArchive(await portablePlayerRecordFromValue(record));
    await expect(readPlayerArchive(raw.replace('archive.v1','archive.v2'))).rejects.toThrow('Invalid');
    await expect(readPlayerArchive(raw.replace('Nguyễn Văn A','Nguyen Van A'))).rejects.toThrow('Invalid');
    await expect(readPlayerArchive(raw.replace('"schema":','"schema":"forged","schema":'))).rejects.toThrow('Invalid');
    const duplicate=JSON.stringify(record).replace('"passing":12','"passing":11,"passing":12');
    expect(duplicate).not.toBe(JSON.stringify(record));
    await expect(portablePlayerRecord(duplicate)).rejects.toThrow('Invalid');
    const hidden={...record,dataset:{...record.dataset,players:record.dataset.players.map(p=>({...p,actualCa:199}))}};
    await expect(portablePlayerRecordFromValue(hidden)).rejects.toThrow('Invalid');
    const forged=JSON.stringify(hidden);
    const sha=await localTextSha256(forged,MAX_PLAYER_ARCHIVE_BYTES);
    await expect(readPlayerArchive(`{"schema":"managerhub.player-export-archive.v1","sha256":"${sha}","record":${forged}}`)).rejects.toThrow('Invalid');
  });

  it('rejects forged summaries, stale catalogues, existing IDs and full capacity',async()=>{
    const portable=await portablePlayerRecordFromValue(record);
    await expect(verifyPortablePlayerRecord({...portable,summary:{...portable.summary,fileName:'different.csv'}})).rejects.toThrow('Invalid');
    const current=[summarizeSavedExport({...record,id:'other'})];
    expect(()=>assertPlayerArchiveAddition(portable,current,current)).not.toThrow();
    expect(()=>assertPlayerArchiveAddition(portable,[],current)).toThrow('changed');
    expect(()=>assertPlayerArchiveAddition(portable,[portable.summary],[portable.summary])).toThrow('conflicting');
    const full=Array.from({length:20},(_,i)=>({...portable.summary,id:'other-'+i}));
    expect(()=>assertPlayerArchiveAddition(portable,full,full)).toThrow('limit');
  });

  it('rejects oversized file before parsing',async()=>{
    await expect(readPlayerArchive('x'.repeat(MAX_PLAYER_ARCHIVE_BYTES+1))).rejects.toThrow('limit');
  });
});
