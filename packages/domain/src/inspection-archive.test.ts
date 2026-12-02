import { describe, expect, it } from 'vitest';
import { localContentSha256 } from './local-content-hash';
import { createInspectionArchive, readInspectionArchive, previewInspectionArchive, mergeInspectionArchive, MAX_INSPECTION_ARCHIVE_BYTES } from './inspection-archive';
import type { SaveIdentity } from './types';

const record = (id: number): SaveIdentity => {
  const sha256 = id.toString(16).padStart(64,'0');
  return {id:sha256,sha256,name:'Mùa giải 🎯.fm',importedAt:'2026-12-01T10:00:00.000Z',lastModified:0,
    size:256, signature:'02 01 61 66 65 2E',detectedFamily:'afe',edition:null,build:null,
    support:'signature_only',inspectionStatus:'inspected',warnings:[],archiveIndex:null};
};

describe('portable inspection metadata archive', () => {
  it('round trips Unicode metadata with exact UTF-8 checksum',async () => {
    const rows=[record(1),record(2)];
    const raw=await createInspectionArchive(rows);
    const decoded=await readInspectionArchive(raw);
    expect(decoded.records).toEqual(rows);
    expect(decoded.archive.sha256).toBe(await localContentSha256(decoded.records,MAX_INSPECTION_ARCHIVE_BYTES));
  });
  it('rejects corruption, forged keys, duplicate IDs and duplicate JSON fields', async () => {
    const raw=await createInspectionArchive([record(1)]);
    const archive=JSON.parse(raw);
    await expect(readInspectionArchive(raw.replace('Mùa giải','Mua giai'))).rejects.toThrow('Invalid');
    await expect(readInspectionArchive(raw.replace('"schema":','"schema":"evil","schema":'))).rejects.toThrow('Invalid');
    await expect(readInspectionArchive(JSON.stringify({...archive,schema:'managerhub.inspection-archive.v2'}))).rejects.toThrow('Invalid');
    await expect(createInspectionArchive([record(1),record(1)])).rejects.toThrow('Invalid');
    const forged=[{...record(1),rawSave:'private'}];
    await expect(createInspectionArchive(forged)).rejects.toThrow('Invalid');
    await expect(readInspectionArchive(JSON.stringify({...archive,records:forged,sha256:await localContentSha256(forged,MAX_INSPECTION_ARCHIVE_BYTES)}))).rejects.toThrow('Invalid');
  });
  it('previews add-only merges, exact duplicates, conflicts and stale baseline',async()=>{
    const current=[record(1)];
    const source=await readInspectionArchive(await createInspectionArchive([record(1),record(2)]));
    const preview=previewInspectionArchive(source,current);
    expect(preview.additions).toEqual([record(2)]);
    expect(preview.duplicates).toEqual([record(1)]);
    expect(mergeInspectionArchive(preview,current)).toEqual([record(1),record(2)]);
    expect(()=>mergeInspectionArchive(preview,[record(3)])).toThrow('changed');
    const conflict=previewInspectionArchive(source,[{...record(1),name:'another.fm'}]);
    expect(conflict.conflicts).toHaveLength(1);
    expect(()=>mergeInspectionArchive(conflict,conflict.baseline)).toThrow('conflicting');
  });
  it('enforces byte and count ceilings before publication',async()=>{
    await expect(readInspectionArchive('x'.repeat(MAX_INSPECTION_ARCHIVE_BYTES+1))).rejects.toThrow('limit');
    const full=Array.from({length:50},(_,i)=>record(i));
    const preview=previewInspectionArchive(await readInspectionArchive(await createInspectionArchive([record(51)])),full);
    expect(preview.exceedsCapacity).toBe(true);
    expect(()=>mergeInspectionArchive(preview,full)).toThrow('limit');
    await expect(createInspectionArchive([...full,record(51)])).rejects.toThrow('Invalid');
  });
});
