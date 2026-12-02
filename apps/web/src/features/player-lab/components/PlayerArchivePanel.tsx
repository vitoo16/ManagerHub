import { useEffect, useId, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button, Icon, Status } from '@managerhub/ui';
import { MAX_SAVED_PLAYER_EXPORTS, sameSavedPlayerExportSummary, type SavedPlayerExportSummary } from '@managerhub/domain';
import {
  encodePlayerArchive, INVALID_PLAYER_ARCHIVE, MAX_PLAYER_ARCHIVE_BYTES, PLAYER_ARCHIVE_LIMIT,
  readPlayerArchive, samePlayerArchiveBaseline, type PortablePlayerRecord
} from '@managerhub/domain/player-archive';
import type { usePlayerLibrary } from '../../../usePlayerLibrary';
import { downloadContent, exportErrorMessage, NATIVE_EXPORT_SAVED } from '../../../download-content';
import { registerTranslationBundle } from '../../../i18n';
import vi from '../../../i18n/player-archive-vi';
registerTranslationBundle(vi);

type Preview = {
  readonly record:PortablePlayerRecord;
  readonly baseline:readonly SavedPlayerExportSummary[];
  readonly status:'new'|'identical'|'conflict'|'full';
};

export default function PlayerArchivePanel({library}:{library:ReturnType<typeof usePlayerLibrary>}) {
  const {t}=useTranslation();
  const [expanded,setExpanded]=useState(false);
  const [selected,setSelected]=useState('');
  const [working,setWorking]=useState(false);
  const [preview,setPreview]=useState<Preview|null>(null);
  const [error,setError]=useState<string|null>(null);
  const [notice,setNotice]=useState<string|null>(null);
  const input=useRef<HTMLInputElement>(null);
  const active=useRef(true), pending=useRef(false);
  const inputId=useId();
  useEffect(()=>{active.current=true;return()=>{active.current=false;};},[]);
  const busy=working || library.activity!==null || !library.ready || library.loading;
  const stale=preview!==null && !samePlayerArchiveBaseline(preview.baseline,library.items);
  const selectedId=library.items.some(row=>row.id===selected)?selected:'';

  async function run(action:()=>Promise<void>) {
    if (busy || pending.current) return;
    pending.current=true;setWorking(true);setError(null);setNotice(null);
    try {await action();}
    catch(cause){
      if(active.current)setError(cause instanceof Error && [INVALID_PLAYER_ARCHIVE,PLAYER_ARCHIVE_LIMIT].includes(cause.message)
        ?cause.message:exportErrorMessage(cause,'Could not read or export the player archive.'));
    }finally{
      pending.current=false;
      if(active.current)setWorking(false);
    }
  }

  function choose(file:File) {
    setPreview(null);
    void run(async()=>{
      if(file.size>MAX_PLAYER_ARCHIVE_BYTES)throw new Error(PLAYER_ARCHIVE_LIMIT);
      const record=await readPlayerArchive(new TextDecoder('utf-8',{fatal:true}).decode(await file.arrayBuffer()));
      const baseline=library.items;
      const existing=baseline.find(row=>row.id===record.summary.id);
      let status:Preview['status']=baseline.length>=MAX_SAVED_PLAYER_EXPORTS?'full':'new';
      if(existing){
        status='conflict';
        if(sameSavedPlayerExportSummary(existing,record.summary)){
          const saved=await library.readArchive(existing.id);
          if(!saved)throw new Error(INVALID_PLAYER_ARCHIVE);
          if(saved.sha256===record.sha256 && saved.raw===record.raw)status='identical';
        }
      }
      if(active.current)setPreview({record,baseline,status});
    });
  }

  function exportSelected(){
    if(!selectedId)return;
    void run(async()=>{
      const record=await library.readArchive(selectedId);
      if(!record)throw new Error(INVALID_PLAYER_ARCHIVE);
      if (!active.current) return;
      const outcome = await downloadContent(encodePlayerArchive(record),'application/json','managerhub-player-export-archive-v1.json',()=>active.current);
      if (active.current && outcome === 'saved') setNotice(NATIVE_EXPORT_SAVED);
    });
  }

  function confirm(){
    if(!preview || stale || preview.status!=='new')return;
    void run(async()=>{
      const saved=await library.importArchive(preview.record,preview.baseline);
      if(active.current){
        setPreview(null);
        if(saved)setNotice('Player archive imported. Open the saved list when you are ready.');
        else setError('Player archive was not confirmed. Retry the library before importing again.');
      }
    });
  }

  return <section className="player-library-migration player-archive" aria-label={t('Player export backup')}>
    <div className="player-library-migration__title"><Icon name="database" size={17}/><strong>{t('Player export backup')}</strong></div>
    <p>{t('Transfer one saved player list between browser and desktop. Original IDs and attributes are preserved; no game save or hidden ability data is included.')}</p>
    {!expanded ? <div className="player-library-migration__actions"><Button disabled={busy} onClick={()=>setExpanded(true)}>{t('Backup or restore player list')}</Button></div> : <>
      <div className="player-archive__controls">
        <label>{t('Player list to back up')}
          <select value={selectedId} disabled={busy} onChange={event=>setSelected(event.target.value)}>
            <option value="">{t('Choose a saved player list…')}</option>
            {library.items.map(row=><option key={row.id} value={row.id}>{row.fileName} ({row.playerCount.toLocaleString()} {t('players')})</option>)}
          </select>
        </label>
        <Button disabled={busy||!selectedId} onClick={exportSelected}>{t('Export player archive')}</Button>
      </div>
      <div className="player-library-migration__actions">
        <label className="visually-hidden" htmlFor={inputId}>{t('Choose player archive')}</label>
        <input ref={input} id={inputId} type="file" className="visually-hidden" accept=".json" tabIndex={-1}
          disabled={busy} onChange={event=>{const file=event.currentTarget.files?.[0];event.currentTarget.value='';if(file)choose(file);}}/>
        <Button disabled={busy} onClick={()=>input.current?.click()}>{t('Choose player archive')}</Button>
        <Button variant="quiet" disabled={working} onClick={()=>{setExpanded(false);setPreview(null);setError(null);setNotice(null);}}>{t('Cancel')}</Button>
      </div>
      {preview && <div className="player-archive__preview">
        <strong>{preview.record.summary.fileName}</strong>
        <p>{preview.record.summary.playerCount.toLocaleString()} {t('players')} · {preview.record.summary.attributeCount} {t('attributes')} · {t('Saved')} {new Date(preview.record.summary.savedAt).toLocaleDateString(t('locale'))}</p>
        <Status tone={preview.status==='new'?'positive':preview.status==='identical'?'neutral':'warning'}>
          {t(preview.status==='new'?'New player list':preview.status==='identical'?'Identical saved player list':preview.status==='conflict'?'Conflicting player list ID':'Player library is full')}
        </Status>
        <p>{t('Import adds a saved list only. The current player selection and existing lists remain unchanged.')}</p>
        {stale&&<p role="alert">{t('Player library changed or contains a conflicting record. Reload and preview the archive again.')}</p>}
        <div className="player-library-migration__actions"><Button variant="primary" disabled={busy||stale||preview.status!=='new'} onClick={confirm}>{t('Confirm player archive import')}</Button></div>
      </div>}
    </>}
    {working&&<p role="status">{t('Checking player archive…')}</p>}
    {error&&<p role="alert">{t(error)}</p>}
    {notice&&<p role="status">{t(notice)}</p>}
  </section>;
}
