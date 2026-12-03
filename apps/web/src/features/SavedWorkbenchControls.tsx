import { useId, useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '@managerhub/ui';
import { decodeFootballWorkbench, encodeFootballWorkbench, footballWorkbenchStorageKey, makeWorkbenchRecord, restoreWorkbenchRecord,
  MAX_WORKBENCH_RECORDS, type FootballWorkbenchBinding, type WorkbenchKind, type WorkbenchRecord, type WorkbenchValues } from '@managerhub/domain';
import { createWorkbenchArchive, previewWorkbenchArchive, previewLegacyWorkbenchArchive, workbenchArchiveStorage, MAX_WORKBENCH_ARCHIVE_BYTES, type WorkbenchArchivePreview } from '@managerhub/domain/football-workbench-archive';
import { downloadContent, exportErrorMessage, NATIVE_EXPORT_SAVED } from '../download-content';
import { readNativeWorkbench, changeNativeWorkbench, readLegacyWorkbenchBinding } from './native-desktop/native-workbench-storage';
import type { GetFootballWorkbenchBinding } from './useFootballWorkbenchBinding';
import '../i18n/register-workbench-i18n';

interface Props<K extends WorkbenchKind> {
  readonly binding: GetFootballWorkbenchBinding;
  readonly kind: K;
  readonly value: WorkbenchValues[K];
  readonly canSave?: boolean;
  readonly onRestore: (value: WorkbenchValues[K]) => void;
  readonly describe?: (value: WorkbenchValues[K]) => string;
  readonly renderSummary?: (records: readonly WorkbenchRecord<K>[]) => ReactNode;
}
type Action = 'save' | 'list' | 'restore' | 'remove' | 'clear';
interface PendingArchive<K extends WorkbenchKind> {
  readonly preview: WorkbenchArchivePreview<K>;
  readonly raw: string | null;
  readonly revision: string;
  readonly legacy: FootballWorkbenchBinding | null;
  readonly legacyRaw?: string;
}

export function SavedWorkbenchControls<K extends WorkbenchKind>({ binding, kind, value, canSave = true, onRestore, describe, renderSummary }: Props<K>) {
  const { t } = useTranslation();
  const [records, setRecords] = useState<readonly WorkbenchRecord<K>[]>([]);
  const [selected, setSelected] = useState('');
  const [opened, setOpened] = useState(false);
  const [loadedRevision, setLoadedRevision] = useState('');
  const [damaged, setDamaged] = useState(false);
  const [confirmClear, setConfirmClear] = useState(false);
  const [confirmRemove, setConfirmRemove] = useState(false);
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState('');
  const revision = useRef(0);
  const archiveInput = useRef<HTMLInputElement>(null);
  const archiveInputId = useId();
  const [pendingArchive, setPendingArchive] = useState<PendingArchive<K> | null>(null);

  useLayoutEffect(() => {
    setPendingArchive(null); setRecords([]); setSelected(''); setOpened(false); setLoadedRevision(''); setDamaged(false); setConfirmClear(false); setConfirmRemove(false); setBusy(false); setNotice('');
    return () => { revision.current++; };
  }, [binding, kind]);

  const run = async (action: Action) => {
    const current = ++revision.current;
    setBusy(true); setNotice(''); setConfirmRemove(false); setConfirmClear(false); setPendingArchive(null);
    try {
      if (typeof binding !== 'function') {
        const currentAction = () => revision.current === current;
        const previous = await readNativeWorkbench(binding, kind, currentAction);
        if (!currentAction()) return;
        let next = previous.records;
        let nextSelected = next.some(record => record.id === selected) ? selected : '';
        if (action === 'save') {
          if (next.length >= MAX_WORKBENCH_RECORDS) throw new Error('workbench_capacity');
          const record = makeWorkbenchRecord(kind, previous.binding, value, crypto.randomUUID(), new Date().toISOString());
          next = [record,...next];
          next = (await changeNativeWorkbench(binding,kind,previous,{action:'save',recordId:record.id,savedAt:record.savedAt,value:record.value},next,currentAction)).records;
          if (!currentAction()) return;
          nextSelected = record.id;
          setNotice('Workbench snapshot saved locally.');
        } else if (action === 'restore' || action === 'remove') {
          const record = next.find(item => item.id === selected);
          if (!record) throw new Error('workbench_record_missing');
          if (action === 'restore') {
            onRestore(restoreWorkbenchRecord(record,kind,previous.binding));
            setNotice('Saved assumptions restored. The original save is unchanged.');
          } else {
            next = (await changeNativeWorkbench(binding,kind,previous,{action:'remove',recordId:record.id},next.filter(item=>item.id!==record.id),currentAction)).records;
            if (!currentAction()) return;
            nextSelected = '';
            setNotice('Saved snapshot removed. Current assumptions are unchanged.');
          }
        } else if (action === 'clear') throw new Error('invalid_native_action');
        setRecords(next); setSelected(nextSelected); setOpened(true); setLoadedRevision(previous.binding.revision);
        return;
      }
      const scope = await binding();
      if (revision.current !== current) return;
      const key = footballWorkbenchStorageKey(scope, kind);
      if (action === 'clear') {
        const raw = localStorage.getItem(key);
        let stillDamaged = false;
        try { decodeFootballWorkbench(raw, kind, scope); }
        catch { stillDamaged = true; }
        if (!stillDamaged) {
          setDamaged(false);
          throw new Error('workbench_no_longer_damaged');
        }
        localStorage.removeItem(key);
        setRecords([]); setSelected(''); setOpened(true); setLoadedRevision(scope.revision); setDamaged(false);
        setNotice('Saved snapshots removed. Current assumptions are unchanged.');
        return;
      }
      const raw = localStorage.getItem(key);
      let existing: readonly WorkbenchRecord<K>[];
      try { existing = decodeFootballWorkbench(raw, kind, scope); }
      catch (error) { setDamaged(true); setRecords([]); setSelected(''); setOpened(false); throw error; }
      setDamaged(false);
      let next = existing;
      let nextSelected = existing.some(record => record.id === selected) ? selected : '';
      if (action === 'save') {
        if (existing.length >= MAX_WORKBENCH_RECORDS) throw new Error('workbench_capacity');
        const record = makeWorkbenchRecord(kind, scope, value, crypto.randomUUID(), new Date().toISOString());
        next = [record, ...existing];
        localStorage.setItem(key, encodeFootballWorkbench(next, kind, scope));
        nextSelected = record.id;
        setNotice('Workbench snapshot saved locally.');
      } else if (action === 'restore' || action === 'remove') {
        const record = existing.find(item => item.id === selected);
        if (!record) throw new Error('workbench_record_missing');
        if (action === 'restore') {
          onRestore(restoreWorkbenchRecord(record, kind, scope));
          setNotice('Saved assumptions restored. The original save is unchanged.');
        } else {
          next = existing.filter(item => item.id !== record.id);
          if (next.length) localStorage.setItem(key, encodeFootballWorkbench(next, kind, scope));
          else localStorage.removeItem(key);
          nextSelected = '';
          setNotice('Saved snapshot removed. Current assumptions are unchanged.');
        }
      }
      setRecords(next); setSelected(nextSelected); setOpened(true); setLoadedRevision(scope.revision);
    } catch (error) {
      if (revision.current !== current) return;
      if (typeof binding !== 'function') { setRecords([]); setSelected(''); setOpened(false); setLoadedRevision(''); }
      setNotice((error instanceof Error && error.message === 'workbench_capacity') || error === 'storage_limit'
        ? 'Snapshot limit reached. Remove a saved snapshot before saving another.'
        : error === 'storage_conflict' ? 'Snapshots changed in another session. View them again before editing.'
        : 'Could not access valid saved snapshots for this source and plan. Current assumptions are unchanged.');
    } finally {
      if (revision.current === current) setBusy(false);
    }
  };

  async function runArchive(action: 'export' | 'preview' | 'legacy' | 'confirm', file?: File) {
    const current = ++revision.current;
    const isCurrent = () => revision.current === current;
    setBusy(true); setNotice(''); setConfirmRemove(false); setConfirmClear(false);
    if (action !== 'confirm') setPendingArchive(null);
    try {
      const browser = typeof binding === 'function';
      const native = typeof binding !== 'function' ? await readNativeWorkbench(binding, kind, isCurrent) : null;
      const scope = typeof binding === 'function' ? await binding() : native!.binding;
      if (!isCurrent()) return;
      const key = footballWorkbenchStorageKey(scope, kind);
      const raw = native ? native.raw : localStorage.getItem(key);
      const existing = native ? native.records : decodeFootballWorkbench(raw, kind, scope);
      const storage = browser ? 'browser' : 'native';
      if (action === 'export') {
        if (!raw || !existing.length) {
          setNotice('No saved snapshots for this workbench source and plan.');
          return;
        }
        const archive = await createWorkbenchArchive(raw, storage, kind, scope);
        if (!isCurrent()) return;
        const outcome = await downloadContent(archive, 'application/json', `managerhub-${kind}-workbench-v1.json`, isCurrent);
        if (isCurrent() && outcome !== 'cancelled') setNotice(outcome === 'saved' ? NATIVE_EXPORT_SAVED : 'Snapshot archive download started.');
      } else if (action === 'preview' || action === 'legacy') {
        let archive: string;
        let legacy: FootballWorkbenchBinding | null = null;
        let legacyRaw: string | undefined;
        if (action === 'legacy') {
          if (!native || typeof binding === 'function') throw new Error('invalid_workbench_archive');
          legacy = await readLegacyWorkbenchBinding(binding,kind,native,isCurrent);
          if (!isCurrent()) return;
          const previous = localStorage.getItem(footballWorkbenchStorageKey(legacy,kind));
          if (!previous) {
            setNotice('No previous browser snapshots for this source and plan. Import a browser backup file instead.');
            return;
          }
          legacyRaw = previous;
          archive = await createWorkbenchArchive(previous,'browser',kind,legacy);
        } else {
          if (!file || file.size > MAX_WORKBENCH_ARCHIVE_BYTES) throw new Error('workbench_capacity');
          archive = new TextDecoder('utf-8', {fatal:true}).decode(await file.arrayBuffer());
          if (!isCurrent()) return;
          if (native && typeof binding !== 'function' && workbenchArchiveStorage(archive) === 'browser')
            legacy = await readLegacyWorkbenchBinding(binding,kind,native,isCurrent);
        }
        if (!isCurrent()) return;
        const preview = legacy ? await previewLegacyWorkbenchArchive(archive,kind,legacy,scope,existing)
          : await previewWorkbenchArchive(archive, storage, kind, scope, existing);
        if (!isCurrent()) return;
        setPendingArchive({preview,raw,revision:scope.revision,legacy,legacyRaw});
      } else {
        if (!pendingArchive || pendingArchive.raw !== raw || pendingArchive.revision !== scope.revision) throw 'storage_conflict';
        const {legacy,legacyRaw} = pendingArchive;
        if (legacyRaw !== undefined && (!legacy || localStorage.getItem(footballWorkbenchStorageKey(legacy,kind)) !== legacyRaw))
          throw 'storage_conflict';
        const preview = legacy
          ? await previewLegacyWorkbenchArchive(pendingArchive.preview.archive,kind,legacy,scope,existing)
          : await previewWorkbenchArchive(pendingArchive.preview.archive,storage,kind,scope,existing);
        if (!isCurrent()) return;
        if (preview.conflicts || preview.exceedsCapacity || !preview.additions.length) throw new Error('invalid_workbench_archive');
        let next = preview.merged;
        if (native && typeof binding !== 'function') {
          if (legacyRaw !== undefined && (!legacy || localStorage.getItem(footballWorkbenchStorageKey(legacy,kind)) !== legacyRaw))
            throw 'storage_conflict';
          const change = legacy ? {action:'import_legacy' as const,archive:preview.archive,expectedLegacyRevision:legacy.revision}
            : {action:'import' as const,archive:preview.archive};
          next = (await changeNativeWorkbench(binding,kind,native,change,next,isCurrent)).records;
        } else {
          // Recheck the observed Browser library after asynchronous hashing.
          if (localStorage.getItem(key) !== raw) throw 'storage_conflict';
          localStorage.setItem(key,encodeFootballWorkbench(next,kind,scope));
        }
        if (!isCurrent()) return;
        setPendingArchive(null); setRecords(next); setSelected(''); setOpened(true); setLoadedRevision(scope.revision);
        setNotice(legacy ? 'Compatible browser snapshots copied to device storage. The original browser records and save are unchanged.'
          : 'Snapshot archive imported. Existing snapshots and the original save are unchanged.');
      }
    } catch (error) {
      if (!isCurrent()) return;
      setPendingArchive(null);
      setNotice(error === 'storage_conflict' ? 'Snapshots changed in another session. View them again before editing.'
        : error === 'storage_limit' || (error instanceof Error && error.message === 'workbench_capacity') ? 'Snapshot archive exceeds the storage limit.'
        : exportErrorMessage(error,'Invalid or incompatible snapshot archive. Current assumptions are unchanged.'));
    } finally {
      if (isCurrent()) setBusy(false);
    }
  }

  const selectedRecord = records.find(record => record.id === selected);
  const stale = selectedRecord && selectedRecord.revision !== loadedRevision;
  return <section className="squad-plan-library" aria-label={t('Saved workbench snapshots')}>
    <div className="squad-plan-library__intro">
      <strong>{t('Saved workbench snapshots')}</strong>
      <p>{t(typeof binding === 'function' ? 'Keep up to {{count}} snapshots per source, club and plan on this browser. Restore requires the exact matching starting eleven and visible data. Nothing is stored automatically.' : 'Keep up to {{count}} snapshots per source, club and plan on this device. Restore requires the exact matching starting eleven and visible data. Nothing is stored automatically.', { count: MAX_WORKBENCH_RECORDS })}</p>
      {typeof binding !== 'function' && <p>{t('Browser snapshots can be copied only when this exact source, plan and visible revision match. Older records remain in their original storage or backup.')}</p>}
    </div>
    <div className="squad-plan-library__actions">
      <Button type="button" disabled={busy || !canSave} onClick={() => void run('save')}>{t('Save workbench snapshot')}</Button>
      <Button type="button" variant="quiet" disabled={busy} onClick={() => void run('list')}>{t('View saved snapshots')}</Button>
    </div>
    <div className="squad-plan-library__actions">
      <Button type="button" variant="quiet" disabled={busy} onClick={() => void runArchive('export')}>{t('Export snapshot backup')}</Button>
      <label htmlFor={archiveInputId} className="visually-hidden">{t('Choose snapshot archive')}</label>
      <input id={archiveInputId} ref={archiveInput} type="file" className="visually-hidden" accept=".json" tabIndex={-1} disabled={busy}
        onChange={event => { const file = event.currentTarget.files?.[0]; event.currentTarget.value = ''; if (file) void runArchive('preview',file); }}/>
      <Button type="button" variant="quiet" disabled={busy} onClick={() => archiveInput.current?.click()}>{t('Import snapshot backup')}</Button>
      {typeof binding !== 'function' && <Button type="button" variant="quiet" disabled={busy} onClick={() => void runArchive('legacy')}>{t('Check previous browser snapshots')}</Button>}
    </div>
    {pendingArchive && <div className="squad-plan-library__archive">
      <strong>{t(pendingArchive.legacy ? 'Browser snapshot migration preview' : 'Snapshot archive preview')}</strong>
      <p role="status">{t('{{add}} new · {{duplicate}} identical · {{conflict}} conflicting', {add:pendingArchive.preview.additions.length,duplicate:pendingArchive.preview.duplicates,conflict:pendingArchive.preview.conflicts})}</p>
      {pendingArchive.preview.additions.length > 0 && <ul className="squad-plan-library__archive-list">
        {pendingArchive.preview.additions.map(record => <li key={record.id}>
          {describe ? describe(record.value) + ' · ' : ''}{new Date(record.savedAt).toLocaleString()}
          {record.revision !== pendingArchive.revision ? ' · ' + t('Different squad revision') : ''}
        </li>)}
      </ul>}
      {pendingArchive.preview.skipped > 0 && <p role="status">{t('Browser records skipped (different revision): {{count}}.',{count:pendingArchive.preview.skipped})}</p>}
      {pendingArchive.legacy && <p>{t('Only exact current-revision snapshots can be copied. The original browser data or backup file stays unchanged.')}</p>}
      {pendingArchive.preview.stale > 0 && <p>{t('{{count}} new snapshots belong to an older revision and cannot be restored to the current plan.',{count:pendingArchive.preview.stale})}</p>}
      <p>{t('Import adds new records only. Existing records are never replaced.')}</p>
      {pendingArchive.preview.conflicts > 0 && <p role="alert">{t('Snapshot archive contains conflicting records.')}</p>}
      {pendingArchive.preview.exceedsCapacity && <p role="alert">{t('Snapshot archive exceeds the storage limit.')}</p>}
      <div className="squad-plan-library__actions">
        <Button type="button" disabled={busy || !!pendingArchive.preview.conflicts || pendingArchive.preview.exceedsCapacity || !pendingArchive.preview.additions.length} onClick={() => void runArchive('confirm')}>{t(pendingArchive.legacy ? 'Confirm browser snapshot copy' : 'Confirm snapshot import')}</Button>
        <Button type="button" variant="quiet" disabled={busy} onClick={() => setPendingArchive(null)}>{t('Cancel')}</Button>
      </div>
    </div>}
    {opened && (records.length ? <>
      <label className="editor-field saved-workbench-choice"><span>{t('Saved snapshot')}</span><select value={selected} disabled={busy} onChange={event => { setSelected(event.target.value); setConfirmRemove(false); }}>
        <option value="">—</option>{records.map(record => <option key={record.id} value={record.id}>
          {describe ? describe(record.value) + ' · ' : ''}{new Date(record.savedAt).toLocaleString()}{record.revision !== loadedRevision ? ' · ' + t('Different squad revision') : ''}
        </option>)}
      </select></label>
      <div className="squad-plan-library__actions">
        <Button type="button" variant="quiet" disabled={busy || !selected || stale} onClick={() => void run('restore')}>{t('Restore selected snapshot')}</Button>
        {confirmRemove ? <>
          <Button type="button" variant="danger" disabled={busy || !selected} onClick={() => void run('remove')}>{t('Confirm remove snapshot')}</Button>
          <Button type="button" variant="quiet" disabled={busy} onClick={() => setConfirmRemove(false)}>{t('Cancel')}</Button>
        </> : <Button type="button" variant="quiet" disabled={busy || !selected} onClick={() => setConfirmRemove(true)}>{t('Remove selected snapshot')}</Button>}
      </div>
    </> : <p>{t('No saved snapshots for this workbench source and plan.')}</p>)}
    {opened && records.length > 0 && renderSummary?.(records)}
    {stale && <p role="status">{t('This snapshot belongs to a different squad revision. It can be removed but not restored to the current plan.')}</p>}
    {damaged && <div className="squad-plan-library__actions">
      {confirmClear ? <>
        <Button type="button" variant="danger" disabled={busy} onClick={() => void run('clear')}>{t('Confirm clear damaged snapshots')}</Button>
        <Button type="button" variant="quiet" disabled={busy} onClick={() => setConfirmClear(false)}>{t('Cancel')}</Button>
      </> : <Button type="button" variant="quiet" disabled={busy} onClick={() => setConfirmClear(true)}>{t('Clear damaged snapshots')}</Button>}
    </div>}
    {notice && <p role="status" aria-live="polite" className="squad-plan-library__notice">{t(notice)}</p>}
  </section>;
}
