import { useCallback, useEffect, useRef, useState } from 'react';
import { invoke, isTauri } from '@tauri-apps/api/core';
import {
  MAX_HISTORICAL_SNAPSHOTS, alignEditorToSavedRealism, isHistoricalSnapshotSummary,
  parseHistoricalSnapshotRecord, sameHistoricalSnapshotSummary, toHistoricalSnapshotSummary,
  type HistoricalSnapshotMode as Mode, type HistoricalSnapshotRecord as Record,
  type HistoricalSnapshotSummary as Summary
} from '@managerhub/domain';
import {
  assertHistoricalArchiveAddition, assertHistoricalArchiveCompanion, HISTORICAL_ARCHIVE_COMPANION,
  HISTORICAL_ARCHIVE_CONFLICT, HISTORICAL_ARCHIVE_LIMIT, MAX_HISTORICAL_PROJECTION_BYTES, portableHistoricalProjection,
  type HistoricalArchive, type HistoricalArchiveDescriptor
} from '@managerhub/domain/historical-archive';
import {
  getHistoricalSnapshot, listLegacyHistoricalSnapshots, readLegacyHistoricalSnapshot,
  type HistoricalSnapshotSaveResult as SaveResult
} from '@managerhub/storage/historical-live-snapshots';
import { announceHistoricalLibraryCommit, onHistoricalLibraryCommit } from '../../historical-library-sync';

const LIMIT = MAX_HISTORICAL_PROJECTION_BYTES;
const ERROR = 'Could not access the device historical library. Retry to check current data. Previous browser records remain untouched.';
const CONFLICT = 'The historical library changed or the operation could not be verified. Retry to read current device metadata.';
const CAPACITY = 'The device already holds 10 historical snapshots in a required mode. No existing snapshot was replaced.';
const LARGE = 'The historical projection exceeds the device storage limit.';
const isToken = (value: unknown): value is string => typeof value === 'string' && /^[a-f0-9]{64}$/u.test(value);
type Activity = 'opening' | 'saving' | 'deleting' | 'clearing' | 'migrating' | 'importing' | null;
interface Snapshot {
  readonly token: string;
  readonly exists: boolean;
  readonly initialized: boolean;
  readonly items: Summary[];
  readonly pending: Summary[];
}
interface View {
  readonly mode: Mode;
  readonly snapshot: Snapshot | null;
  readonly legacy: Summary[] | null;
  readonly loading: boolean;
  readonly error: string | null;
  readonly activity: Activity;
  readonly syncedExternalRevision: number | null;
}
function initial(mode: Mode): View {
  return {mode,snapshot:null,legacy:null,loading:true,error:null,activity:null,syncedExternalRevision:null};
}
function summaryList(value: unknown,mode:Mode): value is Summary[] {
  return Array.isArray(value) && value.length <= MAX_HISTORICAL_SNAPSHOTS &&
    value.every(item=>isHistoricalSnapshotSummary(item) && item.mode===mode) &&
    new Set(value.map(item=>item.id)).size===value.length &&
    new Set(value.map(item=>item.sourceSha256)).size===value.length;
}
function parseSnapshot(value:unknown,mode:Mode):Snapshot {
  if (!value || typeof value!=='object' || Object.keys(value).length!==5) throw new Error(CONFLICT);
  const s=value as Partial<Snapshot>;
  if (!isToken(s.token) || typeof s.exists!=='boolean' || typeof s.initialized!=='boolean' ||
      !summaryList(s.items,mode) || !summaryList(s.pending,mode) ||
      (!s.exists && (s.initialized || s.items.length>0 || s.pending.length>0)) ||
      (!s.initialized && s.pending.length>0)) throw new Error(CONFLICT);
  return {token:s.token,exists:s.exists,initialized:s.initialized,items:s.items,pending:s.pending};
}
function sameList(a:readonly Summary[],b:readonly Summary[]):boolean {
  return a.length===b.length && a.every(row=>b.some(expected=>sameHistoricalSnapshotSummary(row,expected)));
}
function accept(actual:Snapshot,items:readonly Summary[],pending:readonly Summary[]):Snapshot {
  if (!actual.initialized || !actual.exists || !sameList(actual.items,items) || !sameList(actual.pending,pending)) throw new Error(CONFLICT);
  return actual;
}
async function read(mode:Mode):Promise<Snapshot> {
  return parseSnapshot(await invoke('read_native_historical_library',{mode}),mode);
}
async function control(mode:Mode,before:Snapshot,action:{kind:'begin';summaries:Summary[]}|{kind:'finish_partial'}):Promise<Snapshot> {
  const result=parseSnapshot(await invoke('change_native_historical_library',{mode,expected:before.token,action}),mode);
  return accept(result,before.items,action.kind==='begin'?action.summaries:[]);
}
function message(cause:unknown):string {
  if (cause==='storage_limit') return CAPACITY;
  if (cause instanceof Error && [CONFLICT,LARGE,HISTORICAL_ARCHIVE_COMPANION,HISTORICAL_ARCHIVE_CONFLICT,HISTORICAL_ARCHIVE_LIMIT].includes(cause.message)) return cause.message;
  return ERROR;
}
async function readRecord(mode:Mode,summary:Summary):Promise<Record> {
  const raw:unknown=await invoke('open_native_historical_snapshot',{mode,id:summary.id});
  if (typeof raw!=='string' || raw.length>LIMIT) throw new Error(CONFLICT);
  const record=parseHistoricalSnapshotRecord(JSON.parse(raw));
  if (record.mode!==mode || !sameHistoricalSnapshotSummary(toHistoricalSnapshotSummary(record),summary)) throw new Error(CONFLICT);
  return record;
}
/** Single read adapter for the list, saved mode switching and historical comparison.
 * A native error is never a reason to query a previous browser record. */
export async function openHistoricalSnapshot(id:string,mode:Mode):Promise<Record> {
  if (!isTauri()) return getHistoricalSnapshot(id,mode);
  const current=await read(mode);
  const summary=current.items.find(row=>row.id===id);
  if (!summary) throw new Error(CONFLICT);
  return readRecord(mode,summary);
}
async function stage(mode:Mode,expected:string,record:Record):Promise<string> {
  if (record.mode!==mode) throw new Error(CONFLICT);
  return stageRaw(mode,expected,JSON.stringify(record));
}
async function stageRaw(mode:Mode,expected:string,raw:string):Promise<string> {
  // Rust enforces the exact UTF-8 byte ceiling. Avoid another full-sized
  // TextEncoder allocation solely for a redundant client-side byte count.
  if (raw.length>LIMIT) throw new Error(LARGE);
  const token:unknown=await invoke('stage_native_historical_snapshot',{mode,expected,raw});
  if (!isToken(token)) throw new Error(CONFLICT);
  return token;
}
async function readArchiveProjection(summary:Summary,companionSha:string|null):Promise<HistoricalArchive> {
  const raw:unknown=await invoke('open_native_historical_snapshot',{mode:summary.mode,id:summary.id});
  if (typeof raw!=='string') throw new Error(CONFLICT);
  const archive=await portableHistoricalProjection(raw,summary.mode,companionSha);
  if (!sameHistoricalSnapshotSummary(archive.summary,summary)) throw new Error(CONFLICT);
  return archive;
}
/** Read only the redacted sibling, then release its payload before opening Editor. */
async function companionDescriptor(editor:Summary,expected:string):Promise<HistoricalArchiveDescriptor|null> {
  const catalogue=await read('realism');
  if (catalogue.token!==expected) throw new Error(CONFLICT);
  const sibling=catalogue.items.find(row=>row.id===editor.id);
  if (!sibling || !sameHistoricalSnapshotSummary({...editor,mode:'realism'},sibling)) return null;
  const {summary,binding,pairIdentity}=await readArchiveProjection(sibling,null);
  return {summary,binding,pairIdentity};
}
function parseResult(value:unknown,mode:Mode):SaveResult {
  if (!value || typeof value!=='object' || Object.keys(value).length!==2) throw new Error(CONFLICT);
  const r=value as Partial<SaveResult>;
  if (!isHistoricalSnapshotSummary(r.summary) || r.summary.mode!==mode ||
      (r.status!=='saved' && r.status!=='duplicate' && r.status!=='upgraded')) throw new Error(CONFLICT);
  return {status:r.status,summary:r.summary};
}
function matchingPair(editor:Summary,realism:Summary):boolean {
  return realism.mode==='realism' && editor.id===realism.id && editor.sourceSha256===realism.sourceSha256 &&
    editor.sourceSize===realism.sourceSize && editor.fileName===realism.fileName &&
    editor.importedAt===realism.importedAt && editor.capturedAt===realism.capturedAt &&
    editor.careerLabel===realism.careerLabel && editor.status===realism.status &&
    editor.playerCount===realism.playerCount;
}

/** Stage each projection separately; commit with small tokens, never both JSON strings in one IPC.
 * During Editor migration the redacted legacy sibling is opened only after explicit consent. */
async function write(before:Snapshot,record:Record,paired:()=>Promise<Record>,legacy:Summary|null,active:()=>boolean) {
  const mode=record.mode;
  const original=toHistoricalSnapshotSummary(record);
  if (legacy && !sameHistoricalSnapshotSummary(original,legacy)) throw new Error(CONFLICT);
  const duplicate=before.items.find(row=>row.sourceSha256===original.sourceSha256);
  let existingRealism:Summary|undefined;
  let canonical=record;
  if (mode==='editor' && !duplicate) {
    const real=await read('realism');
    if (real.token!==before.token || !active()) throw new Error(CONFLICT);
    existingRealism=real.items.find(row=>row.sourceSha256===original.sourceSha256);
    if (existingRealism) canonical=alignEditorToSavedRealism(record,await readRecord('realism',existingRealism));
  }
  let primaryToken:string|null=null,realismToken:string|null=null;
  try {
    if (!active()) throw new Error(CONFLICT);
    const expectedSummary=canonical===record?original:toHistoricalSnapshotSummary(canonical);
    primaryToken=await stage(mode,before.token,canonical);
    if (!active()) throw new Error(CONFLICT);
    if (mode==='editor' && !duplicate && !existingRealism) {
      const pair=await paired();
      if (!matchingPair(expectedSummary,toHistoricalSnapshotSummary(pair)) || !active()) throw new Error(CONFLICT);
      realismToken=await stage('realism',before.token,pair);
    }
    if (!active()) throw new Error(CONFLICT);
    const result=parseResult(await invoke('commit_native_historical_snapshot',{request:{
      mode,expected:before.token,primaryToken,realismToken,legacy,archive:null
    }}),mode);
    const expectedStatus=duplicate?'duplicate':existingRealism?'upgraded':'saved';
    if (result.status!==expectedStatus || !sameHistoricalSnapshotSummary(result.summary,duplicate??expectedSummary)) throw new Error(CONFLICT);
    // Independently reread the catalogue. An unexpected acknowledgement cannot mark a UI record saved.
    const after=accept(await read(mode),duplicate?before.items:[...before.items,expectedSummary],
      before.pending.filter(row=>!legacy || !sameHistoricalSnapshotSummary(row,legacy)));
    return {result,after};
  } catch(cause) {
    // A lost commit acknowledgement may mean it already succeeded; old-token
    // aborts are rejected. The next retry rereads authoritative native metadata.
    for (const [projection,token] of [[mode,primaryToken],['realism',realismToken]] as const) {
      if (token) await invoke('abort_native_historical_snapshot',{mode:projection,expected:before.token,token}).catch(()=>undefined);
    }
    throw cause;
  }
}

export function useNativeHistoricalSnapshotLibrary(mode:Mode,enabled:boolean) {
  const [view,setView]=useState<View>(()=>initial(mode));
  const [refresh,setRefresh]=useState(0);
  const [external,setExternal]=useState(0);
  const generation=useRef(0);
  const inFlight=useRef(false);
  const currentRef=useRef(view);
  const currentMode=useRef(mode);
  currentMode.current=mode;
  const publish=useCallback((next:View)=>{
    currentRef.current=next;
    setView(next);
  },[]);
  const patch=useCallback((next:Partial<View>)=>publish({...currentRef.current,...next}),[publish]);
  useEffect(()=>enabled?onHistoricalLibraryCommit(()=>setExternal(n=>n+1)):undefined,[enabled]);

  useEffect(()=>{
    if (!enabled) return;
    const turn=++generation.current;
    let cancelled=false;
    const active=()=>!cancelled && generation.current===turn && currentMode.current===mode;
    publish(initial(mode));
    void (async()=>{
      try {
        const next=await read(mode);
        if (!active()) return;
        let legacy:Summary[]|null=null;
        if (!next.initialized) {
          const previous=await listLegacyHistoricalSnapshots(mode);
          if (!active()) return;
          if (!summaryList(previous,mode)) throw new Error(CONFLICT);
          if (previous.length) legacy=previous;
          // A fresh empty probe must not create a device catalogue. The first explicit save/delete initializes this mode.
        }
        if (active()) patch({snapshot:next,legacy,loading:false,error:null,syncedExternalRevision:external+refresh});
      } catch(cause) {
        if (active()) patch({loading:false,error:message(cause),syncedExternalRevision:external+refresh});
      }
    })();
    return ()=>{cancelled=true;generation.current+=1;};
  },[mode,enabled,refresh,external,publish,patch]);

  const mutate=useCallback(async<T,>(activity:Activity,operation:(before:Snapshot,active:()=>boolean)=>Promise<T>):Promise<T|null>=>{
    const current=currentRef.current;
    if (!enabled || inFlight.current || current.mode!==mode || current.loading || current.error || !current.snapshot) return null;
    const turn=generation.current;
    const active=()=>generation.current===turn && currentMode.current===mode;
    inFlight.current=true;
    patch({activity,error:null});
    try {
      const result=await operation(current.snapshot,active);
      return active()?result:null;
    } catch(cause) {
      if (active()) patch({error:message(cause)});
      return null;
    } finally {
      inFlight.current=false;
      if (active()) patch({activity:null});
    }
  },[mode,enabled,patch]);

  const available=useCallback(()=>{
    const s=currentRef.current;
    return s.mode===mode && !!s.snapshot && !s.snapshot.pending.length && !s.legacy && !s.error && !s.loading;
  },[mode]);
  const ensureInitialized=useCallback(async(before:Snapshot,active:()=>boolean):Promise<Snapshot|null>=>{
    if (before.initialized) return before;
    const previous=await listLegacyHistoricalSnapshots(mode);
    if (!active()) return null;
    if (!summaryList(previous,mode)) throw new Error(CONFLICT);
    if (previous.length) {
      patch({legacy:previous});
      return null;
    }
    const next=await control(mode,before,{kind:'begin',summaries:[]});
    if (!active()) return null;
    patch({snapshot:next});
    return next;
  },[mode,patch]);
  const save=useCallback(async(record:Record,pair:Record|null):Promise<SaveResult|null>=>{
    if (!available() || record.mode!==mode) return null;
    return mutate('saving',async(before,active)=>{
      if (mode==='editor' && !pair) throw new Error(CONFLICT);
      const current=await ensureInitialized(before,active);
      if (!current) return null;
      const {result,after}=await write(current,record,async()=>{
        if (!pair) throw new Error(CONFLICT);
        return pair;
      },null,active);
      if (active()) patch({snapshot:after});
      if (result.status!=='duplicate') announceHistoricalLibraryCommit();
      return result;
    });
  },[available,mode,mutate,patch,ensureInitialized]);
  const open=useCallback(async(id:string):Promise<Record|null>=>{
    if (!available()) return null;
    return mutate('opening',async before=>{
      const summary=before.items.find(row=>row.id===id);
      if (!summary) throw new Error(CONFLICT);
      return readRecord(mode,summary);
    });
  },[available,mode,mutate]);
  const readArchive=useCallback(async(id:string):Promise<HistoricalArchive|null>=>{
    if (!available()) return null;
    return mutate('opening',async(before,active)=>{
      const summary=before.items.find(row=>row.id===id);
      if (!summary) throw new Error(CONFLICT);
      const companion=mode==='editor'?await companionDescriptor(summary,before.token):null;
      if (!active()) throw new Error(CONFLICT);
      if (mode==='editor' && !companion) throw new Error(HISTORICAL_ARCHIVE_COMPANION);
      const archive=await readArchiveProjection(summary,companion?.binding.sha256??null);
      if (companion) assertHistoricalArchiveCompanion(archive,companion);
      return archive;
    });
  },[available,mode,mutate]);
  const checkArchiveCompanion=useCallback(async(archive:HistoricalArchiveDescriptor):Promise<boolean>=>{
    if (!available() || archive.summary.mode!==mode) return false;
    if (mode==='realism') return true;
    return (await mutate('opening',async before=>{
      const companion=await companionDescriptor(archive.summary,before.token);
      if (!companion) return false;
      try {assertHistoricalArchiveCompanion(archive,companion);return true;}
      catch {return false;}
    }))===true;
  },[available,mode,mutate]);
  const importArchive=useCallback(async(archive:HistoricalArchive,baseline:readonly Summary[]):Promise<boolean>=>{
    if (!available() || archive.summary.mode!==mode) return false;
    return (await mutate('importing',async(before,active)=>{
      assertHistoricalArchiveAddition(archive,baseline,before.items);
      const current=await ensureInitialized(before,active);
      if (!current || !active()) return false;
      let staged:string|null=null;
      try {
        staged=await stageRaw(mode,current.token,archive.raw);
        if (!active()) throw new Error(CONFLICT);
        const result=parseResult(await invoke('commit_native_historical_snapshot',{request:{
          expected:current.token,mode,primaryToken:staged,realismToken:null,legacy:null,archive:archive.binding
        }}),mode);
        if (result.status!==(mode==='editor'?'upgraded':'saved') || !sameHistoricalSnapshotSummary(result.summary,archive.summary))
          throw new Error(CONFLICT);
        const after=accept(await read(mode),[...current.items,archive.summary],[]);
        if (active()) patch({snapshot:after});
        announceHistoricalLibraryCommit();
        return true;
      } catch(cause) {
        if (staged) await invoke('abort_native_historical_snapshot',{mode,expected:current.token,token:staged}).catch(()=>undefined);
        throw cause;
      }
    }))===true;
  },[available,mode,mutate,ensureInitialized,patch]);
  const remove=useCallback(async(id:string):Promise<boolean>=>{
    if (!available()) return false;
    return (await mutate('deleting',async(before,active)=>{
      if (!before.items.some(row=>row.id===id)) throw new Error(CONFLICT);
      const current=await ensureInitialized(before,active);
      if (!current) return false;
      const response=parseSnapshot(await invoke('remove_native_historical_snapshot',{mode,expected:current.token,id}),mode);
      const after=accept(response,current.items.filter(row=>row.id!==id),[]);
      if (active()) patch({snapshot:after});
      announceHistoricalLibraryCommit();
      return true;
    }))===true;
  },[available,mode,mutate,patch,ensureInitialized]);

  const migrate=useCallback(async(copy:boolean):Promise<boolean>=>{
    const preview=currentRef.current.legacy;
    return (await mutate('migrating',async(before,active)=>{
      let next=before;
      if (preview) {
        next=await control(mode,before,{kind:'begin',summaries:copy?preview:[]});
        if (active()) patch({snapshot:next,legacy:null});
      } else if (!copy && before.pending.length) {
        next=await control(mode,before,{kind:'finish_partial'});
        if (active()) patch({snapshot:next});
      }
      if (!copy) return true;
      while (next.pending.length && active()) {
        const item=next.pending[0]!;
        const record=await readLegacyHistoricalSnapshot(item.id,mode);
        if (!active()) break;
        const {after}=await write(next,record,()=>readLegacyHistoricalSnapshot(item.id,'realism'),item,active);
        next=after;
        if (active()) patch({snapshot:next});
        announceHistoricalLibraryCommit();
      }
      return true;
    }))===true;
  },[mode,mutate,patch]);
  const retry=useCallback(()=>{if (!inFlight.current) setRefresh(n=>n+1);},[]);
  const ready=view.mode===mode && !!view.snapshot && !view.snapshot.pending.length && !view.legacy && !view.error && !view.loading;
  const visible=view.mode===mode?view:initial(mode);
  return {
    desktop:true,ready,items:visible.snapshot?.items??[],loading:visible.loading,activity:visible.activity,
    error:visible.error,legacy:visible.legacy,migrationPending:visible.snapshot?.pending??[],
    syncedExternalRevision:visible.syncedExternalRevision,canClearIncompatible:false,
    save,open,remove,migrate,retry,readArchive,checkArchiveCompanion,importArchive,clearError:retry,reload:async()=>retry(),clearIncompatible:async()=>false
  };
}
