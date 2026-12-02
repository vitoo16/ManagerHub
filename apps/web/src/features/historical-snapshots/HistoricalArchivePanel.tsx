import { useEffect, useId, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button, Icon, Status } from '@managerhub/ui';
import { MAX_HISTORICAL_SNAPSHOTS, sameHistoricalSnapshotSummary, type HistoricalSnapshotMode as Mode, type HistoricalSnapshotSummary as Summary } from '@managerhub/domain';
import {
  historicalArchiveParts, historicalArchiveCollision, HISTORICAL_ARCHIVE_MODE,
  HISTORICAL_ARCHIVE_LIMIT, HISTORICAL_ARCHIVE_COMPANION, HISTORICAL_ARCHIVE_CONFLICT, INVALID_HISTORICAL_ARCHIVE,
  sameHistoricalArchiveBaseline, sameHistoricalArchiveDescriptor, type HistoricalArchiveDescriptor
} from '@managerhub/domain/historical-archive';
import { readHistoricalArchiveFile, HISTORICAL_ARCHIVE_TIMEOUT } from '../../read-historical-archive';
import { downloadContent, exportErrorMessage, NATIVE_EXPORT_SAVED } from '../../download-content';
import { registerTranslationBundle } from '../../i18n';
import translations from '../../i18n/historical-archive-vi';
import type { useHistoricalSnapshotLibrary } from '../../useHistoricalSnapshotLibrary';

registerTranslationBundle(translations);
type Props={library:ReturnType<typeof useHistoricalSnapshotLibrary>;mode:Mode;busy:boolean;onBusy:(busy:boolean)=>void};
type Preview={file:File;descriptor:HistoricalArchiveDescriptor;baseline:readonly Summary[];status:'new'|'conflict'|'identical'|'full'|'companion'};

export function HistoricalArchivePanel({library,mode,busy:blocked,onBusy}:Props) {
  const {t}=useTranslation();
  const [expanded,setExpanded]=useState(false);
  const [selected,setSelected]=useState('');
  const [working,setWorking]=useState(false);
  const [preview,setPreview]=useState<Preview|null>(null);
  const [error,setError]=useState<string|null>(null);
  const [notice,setNotice]=useState<string|null>(null);
  const input=useRef<HTMLInputElement>(null);
  const inputId=useId();
  const alive=useRef(true),pending=useRef(false),controller=useRef<AbortController|null>(null);
  useEffect(()=>{alive.current=true;return()=>{alive.current=false;controller.current?.abort();onBusy(false);};},[onBusy]);
  const busy=blocked||working||library.loading||library.activity!==null||!library.ready||!!library.error;
  const stale=preview!==null&&!sameHistoricalArchiveBaseline(preview.baseline,library.items);
  const selectedId=library.items.some(row=>row.id===selected)?selected:'';

  async function run(operation:(signal:AbortSignal)=>Promise<void>) {
    if (busy||pending.current) return;
    const task=new AbortController();controller.current=task;
    pending.current=true;setWorking(true);onBusy(true);setError(null);setNotice(null);
    try {await operation(task.signal);}
    catch(cause){
      if(alive.current)setError(cause instanceof Error && [HISTORICAL_ARCHIVE_MODE,HISTORICAL_ARCHIVE_LIMIT,HISTORICAL_ARCHIVE_COMPANION,HISTORICAL_ARCHIVE_CONFLICT,INVALID_HISTORICAL_ARCHIVE,HISTORICAL_ARCHIVE_TIMEOUT].includes(cause.message)
        ?cause.message:exportErrorMessage(cause,'Could not read or export the historical archive.'));
    }finally{
      pending.current=false;controller.current=null;
      if(alive.current){setWorking(false);onBusy(false);}
    }
  }
  function choose(file:File) {
    setPreview(null);
    void run(async signal=>{
      const descriptor=await readHistoricalArchiveFile(file,mode,false,signal);
      if(!alive.current)return;
      const baseline=library.items;
      const existing=historicalArchiveCollision(descriptor.summary,baseline);
      let status:Preview['status']=baseline.length>=MAX_HISTORICAL_SNAPSHOTS?'full':'new';
      if(existing){
        status='conflict';
        if(sameHistoricalSnapshotSummary(existing,descriptor.summary)){
          const saved=await library.readArchive(existing.id);
          if(!saved)throw new Error(HISTORICAL_ARCHIVE_CONFLICT);
          if(sameHistoricalArchiveDescriptor(saved,descriptor))status='identical';
        }
      }else if(status==='new' && mode==='editor' && !(await library.checkArchiveCompanion(descriptor)))status='companion';
      if(alive.current)setPreview({file,descriptor,baseline,status});
    });
  }
  function exportSelected(){
    if(!selectedId)return;
    void run(async()=>{
      const archive=await library.readArchive(selectedId);
      if(!archive)throw new Error(HISTORICAL_ARCHIVE_CONFLICT);
      if (!alive.current) return;
      const outcome = await downloadContent(new Blob(historicalArchiveParts(archive),{type:'application/json'}),'application/json',`managerhub-historical-${mode}-archive-v1.json`,()=>alive.current);
      if (alive.current && outcome === 'saved') setNotice(NATIVE_EXPORT_SAVED);
    });
  }
  function confirm(){
    if(!preview||stale||preview.status!=='new')return;
    void run(async signal=>{
      const archive=await readHistoricalArchiveFile(preview.file,mode,true,signal);
      if(!alive.current)return;
      if(!sameHistoricalArchiveDescriptor(preview.descriptor,archive))throw new Error(HISTORICAL_ARCHIVE_CONFLICT);
      const saved=await library.importArchive(archive,preview.baseline);
      if(alive.current){
        setPreview(null);
        if(saved)setNotice('Historical archive restored. Open the saved snapshot when you are ready.');
        else setError('Historical archive was not confirmed. Retry the library and preview it again.');
      }
    });
  }
  return <section className="historical-migration historical-archive" aria-label={t('Historical snapshot backup')}>
    <div className="historical-migration-title"><Icon name="database" size={17}/><strong>{t('Historical snapshot backup')} · {t(mode==='editor'?'Editor':'Realism')}</strong></div>
    <p>{t('Back up one saved projection without storing the source capture or changing the open snapshot.')}</p>
    {mode==='editor' && <small>{t('Editor archives contain exact observed ratings. Keep them private. Back up Realism separately and restore it first.')}</small>}
    {!expanded?<div className="historical-migration-actions"><Button onClick={()=>setExpanded(true)} disabled={busy}>{t('Back up or restore snapshot')}</Button></div>:<>
      <label className="historical-archive-select">{t('Snapshot to back up')}
        <select value={selectedId} onChange={event=>setSelected(event.target.value)} disabled={busy}>
          <option value="">{t('Choose a saved snapshot…')}</option>
          {library.items.map(row=><option key={row.id} value={row.id}>{row.careerLabel} · {row.fileName}</option>)}
        </select>
      </label>
      <div className="historical-migration-actions">
        <Button disabled={busy||!selectedId} onClick={exportSelected}>{t('Export historical archive')}</Button>
        <label htmlFor={inputId} className="visually-hidden">{t('Choose historical archive')}</label>
        <input id={inputId} ref={input} type="file" className="visually-hidden" accept=".json,application/json" disabled={busy} tabIndex={-1}
          onChange={event=>{const file=event.currentTarget.files?.[0];event.currentTarget.value='';if(file)choose(file);}}/>
        <Button disabled={busy} onClick={()=>input.current?.click()}>{t('Choose historical archive')}</Button>
        <Button variant="quiet" disabled={working} onClick={()=>{setExpanded(false);setPreview(null);setError(null);setNotice(null);}}>{t('Cancel')}</Button>
      </div>
      {preview&&<div className="historical-archive-preview">
        <strong>{preview.descriptor.summary.careerLabel}</strong>
        <p>{preview.descriptor.summary.fileName} · {preview.descriptor.summary.playerCount.toLocaleString()} {t('observed records')}</p>
        <Status tone={preview.status==='new'?'positive':preview.status==='identical'?'neutral':'warning'}>
          {t(preview.status==='new'?'New historical snapshot':preview.status==='identical'?'Identical historical snapshot':preview.status==='full'?'Historical library is full':preview.status==='companion'?'Matching Realism archive required':'Conflicting historical snapshot')}
        </Status>
        {preview.status==='companion'&&<p>{t('Restore the exact matching Realism archive first. The Editor projection cannot be restored alone.')}</p>}
        <p>{t('Restoration only adds a saved projection. Existing snapshots and the open record stay unchanged.')}</p>
        {stale&&<p role="alert">{t('The historical library changed or contains a conflicting snapshot. Review the archive again.')}</p>}
        <div className="historical-migration-actions"><Button variant="primary" disabled={busy||stale||preview.status!=='new'} onClick={confirm}>{t('Confirm historical archive restore')}</Button></div>
      </div>}
    </>}
    {working&&<p role="status">{t('Checking historical archive…')}</p>}
    {error&&<p role="alert">{t(error)}</p>}
    {notice&&<p role="status">{t(notice)}</p>}
  </section>;
}
