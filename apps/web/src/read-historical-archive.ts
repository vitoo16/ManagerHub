import { isHistoricalSnapshotSummary, type HistoricalSnapshotMode as Mode } from '@managerhub/domain';
import {
  HISTORICAL_ARCHIVE_LIMIT, INVALID_HISTORICAL_ARCHIVE, MAX_HISTORICAL_ARCHIVE_BYTES, MAX_HISTORICAL_PROJECTION_BYTES,
  type HistoricalArchive, type HistoricalArchiveDescriptor
} from '@managerhub/domain/historical-archive';

const TIMEOUT='Historical archive validation exceeded 90 seconds. Try again after closing other workspaces.';
const hash=(value:unknown)=>typeof value==='string'&&/^[a-f0-9]{64}$/.test(value);

/** One-shot historical worker: preview transfers metadata only, never expanded records. */
export function readHistoricalArchiveFile(file:File,mode:Mode,includeRaw:true,signal:AbortSignal):Promise<HistoricalArchive>;
export function readHistoricalArchiveFile(file:File,mode:Mode,includeRaw:false,signal:AbortSignal):Promise<HistoricalArchiveDescriptor>;
export function readHistoricalArchiveFile(file:File,mode:Mode,includeRaw:boolean,signal:AbortSignal):Promise<HistoricalArchive|HistoricalArchiveDescriptor> {
  if (file.size<1 || file.size>MAX_HISTORICAL_ARCHIVE_BYTES) return Promise.reject(new Error(HISTORICAL_ARCHIVE_LIMIT));
  if (signal.aborted) return Promise.reject(new DOMException('Cancelled','AbortError'));
  return new Promise((resolve,reject)=>{
    const worker=new Worker(new URL('./workers/historical-snapshot.worker.ts',import.meta.url),{type:'module'});
    let settled=false;
    const timer=window.setTimeout(()=>finish(new Error(TIMEOUT)),90_000);
    function finish(error?:Error,result?:HistoricalArchive|HistoricalArchiveDescriptor){
      if(settled)return;
      settled=true;window.clearTimeout(timer);signal.removeEventListener('abort',abort);worker.terminate();
      if(error)reject(error);
      else if(result)resolve(result);
      else reject(new Error(INVALID_HISTORICAL_ARCHIVE));
    }
    function abort(){finish(new DOMException('Cancelled','AbortError'));}
    signal.addEventListener('abort',abort,{once:true});
    if(signal.aborted){abort();return;}
    worker.onerror=()=>finish(new Error(INVALID_HISTORICAL_ARCHIVE));
    worker.onmessageerror=()=>finish(new Error(INVALID_HISTORICAL_ARCHIVE));
    worker.onmessage=event=>{
      const value=event.data as {type?:unknown;message?:unknown;descriptor?:HistoricalArchiveDescriptor;raw?:unknown}|null;
      if(value?.type==='error'&&typeof value.message==='string'&&value.message.length<=2000){finish(new Error(value.message));return;}
      const d=value?.descriptor;
      if(value?.type!=='archive'||!d||!isHistoricalSnapshotSummary(d.summary)||d.summary.mode!==mode||
         !d.binding||!hash(d.binding.sha256)||(mode==='realism'?d.binding.realismSha256!==null:!hash(d.binding.realismSha256))||
         typeof d.pairIdentity!=='string'||d.pairIdentity.length>1_000_000||
         (includeRaw?(typeof value.raw!=='string'||!value.raw.length||value.raw.length>MAX_HISTORICAL_PROJECTION_BYTES):value.raw!==null)){
        finish(new Error(INVALID_HISTORICAL_ARCHIVE));return;
      }
      finish(undefined,includeRaw?{...d,raw:value.raw as string}:d);
    };
    try{worker.postMessage({archive:true,file,mode,includeRaw});}
    catch{finish(new Error(INVALID_HISTORICAL_ARCHIVE));}
  });
}
export const HISTORICAL_ARCHIVE_TIMEOUT=TIMEOUT;
