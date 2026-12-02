import { useEffect, useSyncExternalStore } from 'react';
import { invoke } from '@tauri-apps/api/core';
import {
  MAX_SAVED_PLAYER_EXPORTS, isNativePlayerExport, isNativePlayerExportSummary, makeSavedPlayerExport,
  sameSavedPlayerExportSummary, summarizeSavedExport,
  type PlayerDataset, type SavedPlayerExport, type SavedPlayerExportSummary as Summary
} from '@managerhub/domain';
import { assertPlayerArchiveAddition, MAX_PLAYER_EXPORT_BYTES, portablePlayerRecord, type PortablePlayerRecord } from '@managerhub/domain/player-archive';
import { listLegacyPlayerExports, readLegacyPlayerExport } from '@managerhub/storage';

const LIMIT = MAX_PLAYER_EXPORT_BYTES;
const ERROR = 'Could not access the device player library. Retry to check its current state. Previous browser records remain untouched.';
const CONFLICT = 'Player library changed or the operation could not be verified. Retry to read current device metadata.';
const LARGE = 'Player export exceeds the device storage limit. Previous records remain unchanged.';
export type PlayerLibraryActivity = 'saving' | 'opening' | 'deleting' | 'migrating' | 'importing' | null;
interface Snapshot { readonly token:string; readonly items:Summary[]; readonly pending:Summary[] }
interface State {
  readonly loading:boolean; readonly ready:boolean; readonly activity:PlayerLibraryActivity;
  readonly error:string|null; readonly snapshot:Snapshot|null; readonly legacy:Summary[]|null;
}
const INITIAL:State={loading:true,ready:false,activity:null,error:null,snapshot:null,legacy:null};
let state=INITIAL;
let initialized=false;
const listeners=new Set<()=>void>();
function publish(patch:Partial<State>) { state={...state,...patch}; listeners.forEach(fn=>fn()); }
function subscribe(listener:()=>void) {listeners.add(listener);return ()=>{listeners.delete(listener);};}
const getState=()=>state;
function summaryList(value:unknown):value is Summary[] {
  return Array.isArray(value) && value.length<=MAX_SAVED_PLAYER_EXPORTS && value.every(isNativePlayerExportSummary) &&
    new Set(value.map(row=>row.id)).size===value.length;
}
function snapshot(value:unknown):Snapshot {
  if (!value || typeof value!=='object' || Object.keys(value).length!==3) throw new Error(CONFLICT);
  const s=value as Partial<Snapshot>;
  if (typeof s.token!=='string' || !/^[a-f0-9]{64}$/.test(s.token) || !summaryList(s.items) || !summaryList(s.pending) ||
      s.items.length+s.pending.length>MAX_SAVED_PLAYER_EXPORTS ||
      new Set([...s.items,...s.pending].map(row=>row.id)).size!==s.items.length+s.pending.length) throw new Error(CONFLICT);
  return {token:s.token,items:[...s.items].sort((a,b)=>b.savedAt.localeCompare(a.savedAt)),pending:s.pending};
}
function sameList(actual:readonly Summary[],expected:readonly Summary[]):boolean {
  const byId=new Map(actual.map(item=>[item.id,item]));
  return actual.length===expected.length && expected.every(row=>{const result=byId.get(row.id);return !!result && sameSavedPlayerExportSummary(result,row);});
}
function accept(value:unknown,items:readonly Summary[],pending:readonly Summary[]) {
  const result=snapshot(value);
  if (!sameList(result.items,items) || !sameList(result.pending,pending)) throw new Error(CONFLICT);
  publish({snapshot:result,legacy:null,error:null});
}
function message(cause:unknown) {
  return cause==='storage_limit' || (cause instanceof Error && cause.message===LARGE) ? LARGE :
    cause instanceof Error && cause.message===CONFLICT ? CONFLICT : ERROR;
}
async function retry() {
  if (state.activity || (initialized && state.loading)) return;
  initialized=true;
  publish({loading:true,ready:false,error:null,legacy:null,snapshot:null});
  try {
    const current:unknown=await invoke('read_native_player_library');
    if (current!==null) publish({snapshot:snapshot(current)});
    else {
      const previous=await listLegacyPlayerExports();
      if (!summaryList(previous)) throw new Error(ERROR);
      publish({legacy:previous.length?previous:null});
    }
    publish({ready:true});
  } catch(cause) {publish({error:message(cause)});}
  finally {publish({loading:false});}
}
async function mutate(activity:PlayerLibraryActivity,operation:()=>Promise<void>):Promise<boolean> {
  if (!state.ready || state.loading || state.activity) return false;
  publish({activity,error:null});
  try {await operation();return true;}
  catch(cause) {publish({ready:false,error:message(cause)});return false;}
  finally {publish({activity:null});}
}
function current() { return state.snapshot ?? {token:null,items:[],pending:[]}; }
function available() {return state.ready && !state.legacy && !state.snapshot?.pending.length;}
async function write(record:SavedPlayerExport,legacy:boolean) {
  if (!isNativePlayerExport(record)) throw new Error(ERROR);
  const raw=JSON.stringify(record);
  if (raw.length>LIMIT || new TextEncoder().encode(raw).length>LIMIT) throw new Error(LARGE);
  const before=current(), summary=summarizeSavedExport(record);
  const result:unknown=await invoke('save_native_player_export',{expected:before.token,raw,legacy});
  accept(result,[...before.items,summary],before.pending.filter(row=>row.id!==summary.id));
}
async function migrate(copy:boolean) {
  if (!state.legacy && !state.snapshot?.pending.length) return false;
  // Finishing a partial copy is explicit; it never deletes previous browser records.
  return mutate('migrating',async()=>{
    if (state.legacy) {
      const pending=copy?state.legacy:[];
      const result:unknown=await invoke('change_native_player_library',{expected:null,action:{kind:'begin',summaries:pending}});
      accept(result,[],pending);
    } else if (!copy) {
      const before=current();
      const result:unknown=await invoke('change_native_player_library',{expected:before.token,action:{kind:'finish_partial'}});
      accept(result,before.items,[]);
      return;
    }
    // Shared module has no roster cache: await and release each payload before reading the next.
    while (state.snapshot?.pending.length) {
      const item=state.snapshot.pending[0]!;
      const record=await readLegacyPlayerExport(item.id);
      if (!sameSavedPlayerExportSummary(summarizeSavedExport(record),item)) throw new Error(CONFLICT);
      await write(record,true);
    }
  });
}
async function save(dataset:PlayerDataset) {
  if (!available()) return false;
  return mutate('saving',()=>write(makeSavedPlayerExport(dataset,crypto.randomUUID(),new Date().toISOString()),false));
}
async function remove(id:string) {
  if (!available() || !state.snapshot?.items.some(row=>row.id===id)) return false;
  return mutate('deleting',async()=>{
    const before=current();
    const result:unknown=await invoke('change_native_player_library',{expected:before.token,action:{kind:'remove',id}});
    accept(result,before.items.filter(row=>row.id!==id),[]);
  });
}
async function open(id:string):Promise<PlayerDataset|null> {
  if (!available()) return null;
  const expected=state.snapshot?.items.find(row=>row.id===id);
  if (!expected) return null;
  let result:PlayerDataset|null=null;
  await mutate('opening',async()=>{
    const raw:unknown=await invoke('open_native_player_export',{id});
    if (typeof raw!=='string' || raw.length>LIMIT || new TextEncoder().encode(raw).length>LIMIT) throw new Error(ERROR);
    const record:unknown=JSON.parse(raw);
    if (!isNativePlayerExport(record) || !sameSavedPlayerExportSummary(summarizeSavedExport(record),expected)) throw new Error(CONFLICT);
    result=record.dataset;
  });
  return result;
}

async function readArchive(id:string):Promise<PortablePlayerRecord|null> {
  if (!available()) return null;
  const expected=current().items.find(row=>row.id===id);
  if (!expected) return null;
  let result:PortablePlayerRecord|null=null;
  await mutate('opening',async()=>{
    const raw:unknown=await invoke('open_native_player_export',{id});
    if (typeof raw!=='string') throw new Error(ERROR);
    const record=await portablePlayerRecord(raw);
    if (!sameSavedPlayerExportSummary(record.summary,expected)) throw new Error(CONFLICT);
    result=record;
  });
  return result;
}

async function importArchive(record:PortablePlayerRecord,baseline:readonly Summary[]):Promise<boolean> {
  if (!available()) return false;
  return mutate('importing',async()=>{
    const before=current();
    assertPlayerArchiveAddition(record,baseline,before.items);
    const result:unknown=await invoke('save_native_player_export',{
      expected:before.token,raw:record.raw,legacy:false,archiveSha256:record.sha256
    });
    accept(result,[...before.items,record.summary],[]);
  });
}

/** Shared by Overview, Player Lab and Squad Planner, including hidden retained views.
 * No second roster copy, no browser fallback after native errors, one action at a time. */
export function useNativePlayerLibrary(enabled:boolean) {
  const value=useSyncExternalStore(enabled?subscribe:()=>()=>{},enabled?getState:()=>INITIAL);
  useEffect(()=>{if(enabled && !initialized) void retry();},[enabled]);
  return {
    desktop:true, items:value.snapshot?.items??[], loading:value.loading, activity:value.activity,error:value.error,
    ready:value.ready && !value.legacy && !value.snapshot?.pending.length,
    legacy:value.legacy, migrationPending:value.snapshot?.pending??[], migrate, retry, save, open, remove, readArchive, importArchive,
    clearError:retry
  };
}
