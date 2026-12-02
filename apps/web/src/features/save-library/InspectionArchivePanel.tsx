import { useEffect, useId, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import {
  createInspectionArchive, MAX_INSPECTION_ARCHIVE_BYTES, previewInspectionArchive,
  readInspectionArchive, sameInspectionCatalogues, type InspectionArchivePreview
} from '@managerhub/domain/inspection-archive';
import type { SaveIdentity } from '@managerhub/domain';
import { Button, Status, Surface } from '@managerhub/ui';
import { downloadContent, exportErrorMessage, NATIVE_EXPORT_SAVED } from '../../download-content';

export function InspectionArchivePanel({records, disabled, onImport}: {
  records: readonly SaveIdentity[];
  disabled: boolean;
  onImport: (preview: InspectionArchivePreview) => Promise<boolean>;
}) {
  const {t} = useTranslation();
  const inputId = useId();
  const input = useRef<HTMLInputElement>(null);
  const active = useRef(true);
  const pending = useRef(false);
  const [showImport,setShowImport] = useState(false);
  const [working,setWorking] = useState(false);
  const [preview,setPreview] = useState<InspectionArchivePreview | null>(null);
  const [error,setError] = useState<string | null>(null);
  const [notice,setNotice] = useState<string | null>(null);
  useEffect(() => { active.current = true; return () => {active.current = false;}; }, []);
  const busy = disabled || working;
  const stale = preview !== null && !sameInspectionCatalogues(preview.baseline,records);

  async function run(action: () => Promise<void>) {
    if (busy || pending.current) return;
    pending.current = true;
    setWorking(true);
    setError(null);
    setNotice(null);
    try { await action(); }
    catch (cause) {
      if (active.current) setError(cause instanceof Error && [
        'Invalid or incompatible inspection archive.', 'Inspection archive exceeds the storage limit.'
      ].includes(cause.message) ? cause.message : exportErrorMessage(cause, 'Could not read or export the inspection archive.'));
    } finally {
      pending.current = false;
      if (active.current) setWorking(false);
    }
  }

  function chooseFile(file: File) {
    setPreview(null);
    void run(async () => {
      if (file.size > MAX_INSPECTION_ARCHIVE_BYTES) throw new Error('Inspection archive exceeds the storage limit.');
      const raw = new TextDecoder('utf-8',{fatal:true}).decode(await file.arrayBuffer());
      const source = await readInspectionArchive(raw);
      if (active.current) setPreview(previewInspectionArchive(source,records));
    });
  }

  function exportArchive() {
    void run(async () => {
      const raw = await createInspectionArchive(records);
      if (!active.current) return;
      const outcome = await downloadContent(raw,'application/json','managerhub-inspection-archive-v1.json',()=>active.current);
      if (active.current && outcome === 'saved') setNotice(NATIVE_EXPORT_SAVED);
    });
  }

  function confirm() {
    if (!preview || stale || preview.conflicts.length || preview.exceedsCapacity || !preview.additions.length) return;
    void run(async () => {
      const success = await onImport(preview);
      if (!active.current) return;
      setPreview(null);
      if (success) {
        setShowImport(false);
        setNotice('Inspection archive imported. Original records and save files are unchanged.');
      }
    });
  }

  return <Surface className="saved-decoded-library inspection-archive" aria-label={t('Inspection metadata backup')}>
    <div className="saved-decoded-library__head">
      <div>
        <strong>{t('Inspection metadata backup')}</strong>
        <small>{t('Transfer saved inspection metadata between browser and desktop. No game save, player database or draft is included.')}</small>
      </div>
      <Status tone="neutral">{records.length} / 50</Status>
    </div>
    <div className="saved-decoded-library__actions">
      <Button disabled={busy || !records.length} onClick={exportArchive}>{t('Export inspection archive')}</Button>
      <Button variant="quiet" disabled={busy || showImport} onClick={() => {setShowImport(true);setNotice(null);setError(null);}}>{t('Import inspection archive')}</Button>
    </div>
    {showImport && <div className="inspection-archive__preview">
      <div className="saved-decoded-library__actions">
        <label className="visually-hidden" htmlFor={inputId}>{t('Choose inspection archive')}</label>
        <input id={inputId} ref={input} type="file" className="visually-hidden" accept=".json" tabIndex={-1}
          disabled={busy} onChange={event => {
            const file=event.currentTarget.files?.[0];
            event.currentTarget.value='';
            if (file) chooseFile(file);
          }}/>
        <Button disabled={busy} onClick={() => input.current?.click()}>{t('Choose inspection archive')}</Button>
        <Button variant="quiet" disabled={working} onClick={() => {setShowImport(false);setPreview(null);setError(null);}}>{t('Cancel')}</Button>
      </div>
      {preview && <>
        <p role="status">{t('{{add}} new · {{duplicate}} identical · {{conflict}} conflicting', {add:preview.additions.length,duplicate:preview.duplicates.length,conflict:preview.conflicts.length})}</p>
        <ul className="saved-decoded-library__list" aria-label={t('Archive preview')}>
          {preview.records.map(record => <li className="saved-decoded-library__item" key={record.id}>
            <div className="saved-decoded-library__meta"><strong>{record.name}</strong><small>{record.importedAt}</small></div>
            <Status tone={preview.conflicts.includes(record) ? 'warning' : preview.duplicates.includes(record) ? 'neutral' : 'positive'}>
              {t(preview.conflicts.includes(record) ? 'Conflict' : preview.duplicates.includes(record) ? 'Identical' : 'New record')}
            </Status>
          </li>)}
        </ul>
        <p>{t('Import adds new records only. Existing records are never replaced.')}</p>
        {stale && <p role="alert">{t('Inspection metadata changed. Reload the library and preview the archive again.')}</p>}
        {preview.conflicts.length > 0 && <p role="alert">{t('Inspection archive contains conflicting records.')}</p>}
        {preview.exceedsCapacity && <p role="alert">{t('Inspection archive exceeds the storage limit.')}</p>}
        <div className="saved-decoded-library__actions"><Button variant="primary"
          disabled={busy || stale || preview.conflicts.length > 0 || preview.exceedsCapacity || !preview.additions.length}
          onClick={confirm}>{t('Confirm archive import')}</Button></div>
      </>}
    </div>}
    {working && <p role="status">{t('Checking inspection archive…')}</p>}
    {error && <p role="alert">{t(error)}</p>}
    {notice && <p role="status">{t(notice)}</p>}
  </Surface>;
}
