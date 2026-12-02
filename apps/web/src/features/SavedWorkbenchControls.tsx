import { useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '@managerhub/ui';
import { decodeFootballWorkbench, encodeFootballWorkbench, footballWorkbenchStorageKey, makeWorkbenchRecord, restoreWorkbenchRecord,
  MAX_WORKBENCH_RECORDS, type WorkbenchKind, type WorkbenchRecord, type WorkbenchValues } from '@managerhub/domain';
import { readNativeWorkbench, changeNativeWorkbench } from './native-desktop/native-workbench-storage';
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

  useLayoutEffect(() => {
    setRecords([]); setSelected(''); setOpened(false); setLoadedRevision(''); setDamaged(false); setConfirmClear(false); setConfirmRemove(false); setBusy(false); setNotice('');
    return () => { revision.current++; };
  }, [binding, kind]);

  const run = async (action: Action) => {
    const current = ++revision.current;
    setBusy(true); setNotice(''); setConfirmRemove(false); setConfirmClear(false);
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

  const selectedRecord = records.find(record => record.id === selected);
  const stale = selectedRecord && selectedRecord.revision !== loadedRevision;
  return <section className="squad-plan-library" aria-label={t('Saved workbench snapshots')}>
    <div className="squad-plan-library__intro">
      <strong>{t('Saved workbench snapshots')}</strong>
      <p>{t(typeof binding === 'function' ? 'Keep up to {{count}} snapshots per source, club and plan on this browser. Restore requires the exact matching starting eleven and visible data. Nothing is stored automatically.' : 'Keep up to {{count}} snapshots per source, club and plan on this device. Restore requires the exact matching starting eleven and visible data. Nothing is stored automatically.', { count: MAX_WORKBENCH_RECORDS })}</p>
      {typeof binding !== 'function' && <p>{t('Existing browser snapshots stay in their original storage; they are not imported automatically.')}</p>}
    </div>
    <div className="squad-plan-library__actions">
      <Button type="button" disabled={busy || !canSave} onClick={() => void run('save')}>{t('Save workbench snapshot')}</Button>
      <Button type="button" variant="quiet" disabled={busy} onClick={() => void run('list')}>{t('View saved snapshots')}</Button>
    </div>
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
