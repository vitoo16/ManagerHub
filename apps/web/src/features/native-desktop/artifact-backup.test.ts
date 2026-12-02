import { beforeEach, describe, expect, it, vi } from 'vitest';
import { invoke } from '@tauri-apps/api/core';
import {
  createDefaultSquadPlans, defaultTacticalScenarios, makeSavedSquadPlans, makeSavedTacticalScenarios,
  createSavedScoutShortlist, nativeSaveScopeDigest, squadDatasetSha256,
  SAVED_SQUAD_PLAN_STORAGE_PREFIX, TACTICAL_STORAGE_PREFIX, SCOUT_SHORTLIST_STORAGE_PREFIX,
  type PlayerDataset
} from '@managerhub/domain';
import { createUserArtifactArchive, decodeUserArtifactArchive } from '@managerhub/domain/user-artifact-archive';
import { exportArtifactBackup, reviewArtifactBackup } from './artifact-backup';
import type { NativeSourceSelection } from './native-contract';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
const data: PlayerDataset = {
  fileName:'career.fm', importedAt:'2026-12-01T00:00:00.000Z', source:'decoded_save', saveId:'a'.repeat(64), clubFilterUid:42,
  actualCaAvailable:false, potentialAbilityAvailable:false,
  players:[{id:'a'.repeat(12)+':1001',nativeId:1001,name:'Fixture Keeper',position:'GK',age:24,club:'Fixture',nationality:null,
    attributes:{passing:10},source:'decoded_save',verification:'provisional'}],
  attributeColumns:['passing'],warnings:[]
};
const timestamp = '2026-12-01T00:00:00.000Z';
const current = () => true;
const store = new Map<string,string>();
const native = {id:'7',source:{sha256:data.saveId},context:{managedClub:{uid:42}}} as NativeSourceSelection;
beforeEach(() => {
  store.clear();
  vi.clearAllMocks();
  vi.stubGlobal('localStorage', {
    getItem:(key:string)=>store.get(key)??null,
    setItem:(key:string,value:string)=>store.set(key,value)
  });
});

describe('portable saved artifact backups', () => {
  it('exports browser decoded plans, tactics and shortlist with exactly native source bindings, not roster data', async () => {
    const plans = createDefaultSquadPlans();
    const digest = await squadDatasetSha256(data);
    const scope = await nativeSaveScopeDigest(data.saveId!,42);
    const fixtures = [
      ['squad_plans',SAVED_SQUAD_PLAN_STORAGE_PREFIX,await makeSavedSquadPlans(data,plans,'B',timestamp),scope],
      ['tactical_scenarios',TACTICAL_STORAGE_PREFIX,await makeSavedTacticalScenarios(data,defaultTacticalScenarios(),plans,timestamp),scope],
      ['scout_shortlist',SCOUT_SHORTLIST_STORAGE_PREFIX,await createSavedScoutShortlist(data,[data.players[0]!.id],timestamp),data.saveId!]
    ] as const;
    for (const [kind,prefix,record,portable] of fixtures) {
      const key = prefix+digest;
      store.set(key,JSON.stringify(record));
      const raw = (await exportArtifactBackup({dataset:data},kind,current))!;
      const decoded = await decodeUserArtifactArchive(raw,kind);
      expect(JSON.parse(decoded.raw)).toEqual({...record,[kind==='scout_shortlist'?'rosterSha256':'datasetSha256']:portable});
      expect(raw).not.toContain('Fixture Keeper');
      expect(raw).not.toContain('passing');
      expect(store.get(key)).toBe(JSON.stringify(record));
      // Identical backup does not overwrite. Restore a missing record only after review.
      expect(await reviewArtifactBackup({dataset:data},kind,raw,decoded,false,current)).toBe('identical');
      store.delete(key);
      expect(await reviewArtifactBackup({dataset:data},kind,raw,decoded,false,current)).toBe('available');
      expect(store.has(key)).toBe(false);
      expect(await reviewArtifactBackup({dataset:data},kind,raw,decoded,true,current)).toBe('restored');
      expect(JSON.parse(store.get(key)!)).toEqual(record);
      expect(await reviewArtifactBackup({dataset:data},kind,raw,decoded,true,current)).toBe('identical');
      const foreign = {...data,saveId:'b'.repeat(64)};
      await expect(reviewArtifactBackup({dataset:foreign},kind,raw,decoded,true,current)).rejects.toThrow();
      if(kind!=='scout_shortlist')await expect(reviewArtifactBackup({dataset:{...data,clubFilterUid:43}},kind,raw,decoded,true,current)).rejects.toThrow();
    }
  });
  it('rejects corrupt or differently saved records, and does not import browser CSV digest into a native binding', async () => {
    const plans=createDefaultSquadPlans();
    const saved=await makeSavedSquadPlans(data,plans,'A',timestamp);
    const key=SAVED_SQUAD_PLAN_STORAGE_PREFIX+saved.datasetSha256;
    store.set(key,JSON.stringify(saved));
    const raw=(await exportArtifactBackup({dataset:data},'squad_plans',current))!;
    const decoded=await decodeUserArtifactArchive(raw,'squad_plans');
    store.set(key,JSON.stringify({...saved,active:'B'}));
    expect(await reviewArtifactBackup({dataset:data},'squad_plans',raw,decoded,true,current)).toBe('conflict');
    expect(JSON.parse(store.get(key)!).active).toBe('B');
    await expect(decodeUserArtifactArchive(JSON.stringify({...decoded,raw:decoded.raw+' '}),'squad_plans')).rejects.toThrow();
    await expect(decodeUserArtifactArchive(raw,'tactical_scenarios')).rejects.toThrow();
    const csv={...data,source:'game_export' as const};
    const csvRecord=await makeSavedSquadPlans(csv,plans,'B',timestamp);
    store.set(SAVED_SQUAD_PLAN_STORAGE_PREFIX+csvRecord.datasetSha256,JSON.stringify(csvRecord));
    const csvBackup=(await exportArtifactBackup({dataset:csv},'squad_plans',current))!;
    await expect(reviewArtifactBackup({dataset:data},'squad_plans',csvBackup,await decodeUserArtifactArchive(csvBackup,'squad_plans'),true,current)).rejects.toThrow();
  });
  it('binds native review and commit to the exact archive, revision and acknowledgement', async () => {
    const raw=await createUserArtifactArchive('squad_plans','{"fixture":"data"}');
    const archive=await decodeUserArtifactArchive(raw,'squad_plans');
    vi.mocked(invoke).mockResolvedValueOnce({kind:'squad_plans',sha256:archive.sha256,status:'available'});
    expect(await reviewArtifactBackup({native},'squad_plans',raw,archive,false,current)).toBe('available');
    expect(invoke).toHaveBeenLastCalledWith('review_native_artifact_archive',{id:'7',kind:'squad_plans',archive:raw,expectedSha256:null});
    vi.mocked(invoke).mockResolvedValueOnce({kind:'squad_plans',sha256:archive.sha256,status:'restored'});
    expect(await reviewArtifactBackup({native},'squad_plans',raw,archive,true,current)).toBe('restored');
    expect(invoke).toHaveBeenLastCalledWith('review_native_artifact_archive',{id:'7',kind:'squad_plans',archive:raw,expectedSha256:archive.sha256});
    vi.mocked(invoke).mockResolvedValueOnce({kind:'squad_plans',sha256:'0'.repeat(64),status:'restored'});
    await expect(reviewArtifactBackup({native},'squad_plans',raw,archive,true,current)).rejects.toThrow();
    await expect(reviewArtifactBackup({native},'squad_plans',raw,archive,true,()=>false)).rejects.toThrow('stale_selection');
  });
});
