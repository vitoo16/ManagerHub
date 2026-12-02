import { artifactArchiveLimit, createUserArtifactArchive, decodeUserArtifactArchive, USER_ARTIFACT_ARCHIVE_SCHEMA } from '@managerhub/domain/user-artifact-archive';
import { registerTranslationBundle } from '../i18n';
import artifactVi from '../i18n/artifact-backup-vi';
import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { ATTRIBUTE_LABELS, bindDevelopmentSource, importDevelopmentLibrary, previewDevelopmentRebase, rebaseDevelopmentRecord, MAX_DEVELOPMENT_JSON, decodeDevelopmentLibrary, encodeDevelopmentLibrary, makeDevelopmentRecord,
  restoreDevelopmentRecord, DEVELOPMENT_STORAGE_PREFIX, MAX_DEVELOPMENT_SCENARIOS,
  type DevelopmentBinding, type DevelopmentLibrary, type DevelopmentScenario, type PlayerExport,
  type SavedDevelopmentScenario } from '@managerhub/domain';
import { Button } from '@managerhub/ui';
import { downloadContent, exportErrorMessage, NATIVE_EXPORT_SAVED } from '../download-content';
import { ReportPagination, reportPage } from './ReportPagination';
import { browserDevelopmentStorage, readBrowserDevelopmentLibrary, type DevelopmentLibrarySnapshot, type DevelopmentLibraryStorage } from './development-library-storage';

registerTranslationBundle(artifactVi);

interface Props {
  readonly player: PlayerExport;
  readonly edition: string | null;
  readonly build: string | null;
  readonly sourceId: string;
  readonly scenario: DevelopmentScenario;
  readonly active: 'A' | 'B';
  readonly nativeStorage?: DevelopmentLibraryStorage;
  readonly onRestore: (scenario: DevelopmentScenario) => void;
}
type ActionResult = void | Promise<void>;
type Ready = { binding: DevelopmentBinding; library: DevelopmentLibrary; snapshot: DevelopmentLibrarySnapshot; legacy: DevelopmentLibrary | null };
async function read(binding: DevelopmentBinding, storage: DevelopmentLibraryStorage, native: boolean, current: () => boolean): Promise<Ready> {
  const snapshot = await storage.read(binding, current);
  if (!current()) throw new Error('stale_selection');
  const library = decodeDevelopmentLibrary(snapshot.raw, binding);
  // Only inspect the old same-origin key when a native library genuinely does not exist.
  const legacyRaw = native && snapshot.raw === null ? readBrowserDevelopmentLibrary(binding) : null;
  return { binding, library, snapshot, legacy: legacyRaw === null ? null : decodeDevelopmentLibrary(legacyRaw, binding) };
}

export function DevelopmentScenarioLibrary({ player, edition, build, sourceId, scenario, active, onRestore, nativeStorage }: Props) {
  const { t } = useTranslation();
  const storage = nativeStorage ?? browserDevelopmentStorage;
  const [ready, setReady] = useState<Ready | null>(null);
  const [notice, setNotice] = useState('');
  const [name, setName] = useState('');
  const [selected, setSelected] = useState('');
  const [page, setPage] = useState(0);
  const [incoming, setIncoming] = useState<{ raw: string; library: DevelopmentLibrary } | null>(null);
  const [reading, setReading] = useState(false);
  const [busy, setBusy] = useState(true);
  const [reviewRebase, setReviewRebase] = useState(false);
  const generation = useRef(0);
  const running = useRef(false);
  const [retry, setRetry] = useState(0);
  useEffect(() => {
    const version = ++generation.current;
    const current = () => generation.current === version;
    let binding: DevelopmentBinding | null = null;
    setReady(null);
    setNotice('');
    setBusy(true);
    setIncoming(null);
    setReviewRebase(false);
    setSelected('');
    setReading(false);
    running.current = false;
    const refresh = async () => {
      if (!current() || !binding || running.current) return;
      try {
        const latest = await read(binding, storage, !!nativeStorage, current);
        if (current() && !running.current) setReady(latest);
      } catch {
        if (current() && !running.current) {
          setReady(null);
          setNotice('Saved development scenarios could not be validated or read. Nothing was overwritten.');
        }
      } finally {
        if (current() && !running.current) setBusy(false);
      }
    };
    void bindDevelopmentSource(player, sourceId, edition, build).then(value => {
      if (!current()) return;
      binding = value;
      return refresh();
    }).catch(() => {
      if (current()) {
        setBusy(false);
        setNotice('Development scenario storage is unavailable for this source.');
      }
    });
    const onStorage = (event: StorageEvent) => {
      if (binding && (event.key === null || event.key === DEVELOPMENT_STORAGE_PREFIX + binding.scope)) void refresh();
    };
    window.addEventListener('storage', onStorage);
    return () => { ++generation.current; window.removeEventListener('storage', onStorage); };
  }, [player, sourceId, edition, build, storage, nativeStorage, retry]);
  const records = ready?.library.records ?? [];
  const record = records.find(item => item.id === selected);
  const stale = record && record.revision !== ready?.binding.revision;
  const range = reportPage(records.length, page, 5);
  const rebase = reviewRebase && record && stale && ready ? previewDevelopmentRebase(ready.library, record.id, ready.binding, player) : null;
  const importPreview = incoming?.library.scope === ready?.binding.scope ? incoming?.library : null;
  let nameHasControl = false;
  for (let i = 0; i < name.length; i++) {
    const code = name.charCodeAt(i);
    if (code <= 0x1f || code === 0x7f) {
      nameHasControl = true;
      break;
    }
  }
  const validName = name.trim().length > 0 && name.trim().length <= 80 && !nameHasControl;
  const atLimit = records.length >= MAX_DEVELOPMENT_SCENARIOS;

  const run = async (action: (current: Ready, isCurrent: () => boolean) => ActionResult) => {
    if (!ready || busy || running.current || reading) return;
    const version = generation.current;
    const isCurrent = () => generation.current === version;
    running.current = true;
    setBusy(true);
    try {
      const latest = await read(ready.binding, storage, !!nativeStorage, isCurrent);
      if (!isCurrent()) return;
      if (latest.snapshot.token !== ready.snapshot.token ||
          JSON.stringify(latest.legacy) !== JSON.stringify(ready.legacy)) {
        setReady(latest);
        throw 'storage_conflict';
      }
      await action(latest, isCurrent);
    } catch (error) {
      if (!isCurrent()) return;
      if (error === 'storage_conflict') {
        try {
          const latest = await read(ready.binding, storage, !!nativeStorage, isCurrent);
          if (isCurrent()) setReady(latest);
        } catch { if (isCurrent()) setReady(null); }
        if (isCurrent()) setNotice('The saved development library changed. Review the refreshed list before trying again.');
      } else {
        setNotice(nativeStorage ? 'Scenario action could not be completed. Check device storage and refresh the saved list.' :
          'Scenario action could not be completed. Check the saved list and browser storage.');
      }
    } finally {
      if (isCurrent()) { running.current = false; setBusy(false); }
    }
  };
  const write = async (current: Ready, next: readonly SavedDevelopmentScenario[], isCurrent: () => boolean) => {
    const raw = encodeDevelopmentLibrary({ ...current.library, records: next }, current.binding);
    const snapshot = await storage.write(current.binding, raw, current.snapshot.token, isCurrent);
    if (!isCurrent()) throw new Error('stale_selection');
    setReady({ binding: current.binding, library: decodeDevelopmentLibrary(snapshot.raw, current.binding), snapshot, legacy: null });
    setNotice(nativeStorage ? 'Development scenarios saved on this device.' : 'Development scenarios saved on this browser.');
  };
  const copyLegacy = () => run(async (current, isCurrent) => {
    if (!nativeStorage || !current.legacy || current.snapshot.raw !== null) return;
    if (!window.confirm(t('Copy previous browser development scenarios to device storage? The old records stay unchanged.'))) return;
    // As with JSON import, validate contemporary assumptions; retain older revisions for explicit rebase.
    for (const item of current.legacy.records) {
      if (item.revision === current.binding.revision) restoreDevelopmentRecord(item, current.binding, player);
    }
    await write(current, current.legacy.records, isCurrent);
    setNotice('Previous browser development scenarios copied. The old records stay unchanged.');
  });
  const chooseImport = async (file: File | undefined) => {
    setIncoming(null);
    if (!file || !ready || busy || reading || ready.legacy) return;
    const version = generation.current;
    const isCurrent = () => generation.current === version;
    setReading(true);
    try {
      // Bound UTF-8 bytes before reading; the decoder separately bounds JSON characters.
      if (file.size > artifactArchiveLimit('development_library')) throw new Error('invalid_development_library');
      const text = await file.text();
      const candidate: unknown = JSON.parse(text);
      const raw = candidate && typeof candidate === 'object' && 'schema' in candidate && candidate.schema === USER_ARTIFACT_ARCHIVE_SCHEMA
        ? (await decodeUserArtifactArchive(text, 'development_library')).raw : text;
      if (new TextEncoder().encode(raw).length > MAX_DEVELOPMENT_JSON * 3) throw new Error('invalid_development_library');
      if (!isCurrent()) return;
      importDevelopmentLibrary(raw, ready.library, ready.binding, player);
      setIncoming({ raw, library: decodeDevelopmentLibrary(raw, ready.binding) });
      setNotice('');
    } catch {
      if (isCurrent()) setNotice('Import rejected. Use a compatible JSON for this exact source and player with unique records and available space.');
    } finally {
      if (isCurrent()) setReading(false);
    }
  };
  const confirmImport = () => run(async (current, isCurrent) => {
    if (incoming === null || current.legacy) return;
    const next = importDevelopmentLibrary(incoming.raw, current.library, current.binding, player);
    await write(current, next.records, isCurrent);
    setIncoming(null);
    setPage(0);
    setSelected('');
    setReviewRebase(false);
  });
  const save = () => run(async (current, isCurrent) => {
    if (current.legacy) return;
    const next = makeDevelopmentRecord(current.binding, player, scenario, name.trim(), crypto.randomUUID(), new Date().toISOString());
    await write(current, [next, ...current.library.records], isCurrent);
    setSelected(next.id); setPage(0); setReviewRebase(false);
  });
  const withRecord = (action: (current: Ready, item: SavedDevelopmentScenario, isCurrent: () => boolean) => ActionResult) => run((current, isCurrent) => {
    const item = current.library.records.find(value => value.id === selected);
    if (!item) throw new Error('record_missing');
    return action(current, item, isCurrent);
  });
  const restore = () => withRecord((current, item) => {
    const next = restoreDevelopmentRecord(item, current.binding, player);
    if (!window.confirm(t('Replace the current scenario {{slot}} with the selected saved assumptions?', { slot: active }))) return;
    onRestore(next);
    setNotice('Saved development assumptions restored.');
  });
  const rename = () => withRecord((current, item, isCurrent) =>
    write(current, current.library.records.map(value => value.id === item.id ? { ...value, name: name.trim() } : value), isCurrent));
  const duplicate = () => withRecord(async (current, item, isCurrent) => {
    const next = { ...item, id: crypto.randomUUID(), name: name.trim(), savedAt: new Date().toISOString() };
    await write(current, [next, ...current.library.records], isCurrent);
    setSelected(next.id); setPage(0); setReviewRebase(false);
  });
  const remove = () => withRecord(async (current, item, isCurrent) => {
    if (!window.confirm(t('Delete the selected saved development scenario? Current A/B assumptions will stay unchanged.'))) return;
    await write(current, current.library.records.filter(value => value.id !== item.id), isCurrent);
    setSelected('');
    setReviewRebase(false);
    setNotice('Saved development scenario removed.');
  });
  const saveRebase = () => withRecord(async (current, item, isCurrent) => {
    const next = rebaseDevelopmentRecord(current.library, item.id, current.binding, player, name.trim(), crypto.randomUUID(), new Date().toISOString());
    await write(current, [next, ...current.library.records], isCurrent);
    setSelected(next.id);
    setPage(0);
    setReviewRebase(false);
  });
  const exportRecord = () => withRecord(async (current, item, isCurrent) => {
    const raw = encodeDevelopmentLibrary({ ...current.library, records: [item] }, current.binding);
    setNotice('');
    try {
      const outcome = await downloadContent(raw, 'application/json;charset=utf-8', 'managerhub-development-scenario.json', isCurrent);
      if (isCurrent() && outcome === 'saved') setNotice(NATIVE_EXPORT_SAVED);
    } catch (error) {
      if (isCurrent()) setNotice(exportErrorMessage(error, 'Could not export scenario JSON. Saved scenarios are unchanged.'));
    }
  });
  const exportLibrary = () => run(async (current, isCurrent) => {
    if (!current.library.records.length) return;
    const raw = await createUserArtifactArchive('development_library', encodeDevelopmentLibrary(current.library, current.binding));
    if (!isCurrent()) return;
    setNotice('');
    try {
      const outcome = await downloadContent(raw, 'application/json;charset=utf-8', 'managerhub-development-library-backup-v1.json', isCurrent);
      if (isCurrent() && outcome !== 'cancelled') setNotice(outcome === 'saved' ? NATIVE_EXPORT_SAVED : 'Artifact backup prepared.');
    } catch (error) {
      if (isCurrent()) setNotice(exportErrorMessage(error, 'Could not export the development backup. Saved scenarios are unchanged.'));
    }
  });
  const blocked = busy || reading;
  return <section className="development-library" aria-label={t('Saved development scenarios')}>
    <p className="module-disclaimer">{t(nativeStorage ? 'Save explicit assumptions for this exact source and player on this device. No CA/PA, hidden fields or original save bytes are included. Saved names are your own text. Nothing is restored automatically.' : 'Save explicit assumptions for this exact source and player on this browser. No CA/PA, hidden fields or original save bytes are included. Saved names are your own text. Nothing is restored automatically.')}</p>
    {busy && <p role="status">{t('Reading or saving development scenarios…')}</p>}
    {ready?.legacy && <div>
      <p className="module-disclaimer">{t('Previous browser development scenarios are available: {{count}} records. Copy them before creating a device library. Nothing will be restored automatically.', { count: ready.legacy.records.length })}</p>
      <Button type="button" disabled={blocked} onClick={copyLegacy}>{t('Copy previous browser scenarios')}</Button>
    </div>}
    <label className="editor-field"><span>{t('Scenario name')}</span>
      <input value={name} disabled={blocked} maxLength={80} onChange={event => setName(event.currentTarget.value)}/></label>
    <div className="save-db-actions">
      <Button type="button" disabled={blocked || !ready || !!ready.legacy || !validName || atLimit} onClick={save}>{t('Save scenario {{slot}}', { slot: active })}</Button>
      <Button type="button" variant="quiet" disabled={blocked || !records.length} onClick={exportLibrary}>{t('Export all saved scenarios')}</Button>
      <span>{records.length} / {MAX_DEVELOPMENT_SCENARIOS}</span>
    </div>
    <label className="editor-field"><span>{t('Import scenario JSON')}</span>
      <input type="file" accept=".json,application/json" disabled={blocked || !ready || !!ready.legacy || atLimit} onChange={event => {
        const file = event.currentTarget.files?.[0];
        event.currentTarget.value = '';
        void chooseImport(file);
      }}/></label>
    {importPreview && <div>
      <p>{t('Review imported assumptions: {{count}} records. Nothing will be restored automatically.', { count: importPreview.records.length })}</p>
      <ul>{importPreview.records.map(item => <li key={item.id}>{item.name} — {t(item.revision === ready?.binding.revision ? 'Source matches' : 'Source changed')}</li>)}</ul>
      <div className="save-db-actions">
        <Button type="button" disabled={blocked} onClick={confirmImport}>{t('Confirm scenario import')}</Button>
        <Button type="button" variant="quiet" onClick={() => setIncoming(null)}>{t('Cancel')}</Button>
      </div>
    </div>}
    {atLimit && <p className="module-disclaimer">{t('Delete a saved scenario before adding another.')}</p>}
    {records.length > 0 && <>
      <table className="compare-table" aria-label={t('Saved development scenarios')}>
        <thead><tr><th scope="col">{t('Scenario name')}</th><th scope="col">{t('Source status')}</th></tr></thead>
        <tbody>{records.slice(range.start, range.end).map(item => <tr key={item.id}>
          <th scope="row"><Button type="button" variant="quiet" disabled={blocked} aria-pressed={selected === item.id}
            onClick={() => { setSelected(item.id); setName(item.name); setReviewRebase(false); }}>{item.name}</Button></th>
          <td>{t(item.revision === ready?.binding.revision ? 'Source matches' : 'Source changed')}</td>
        </tr>)}</tbody>
      </table>
      <ReportPagination label={t('Saved development scenarios page')} range={range} onChange={setPage}/>
      {record && <p>{t('Selected saved scenario')}: {record.name}</p>}
      {stale && <p className="module-disclaimer">{t('The visible source values changed. Restore is blocked. Review the targets against the current source before saving a separate rebased copy.')}</p>}
      <div className="save-db-actions">
        <Button type="button" disabled={blocked || !record || stale} onClick={restore}>{t('Restore into scenario {{slot}}', { slot: active })}</Button>
        <Button type="button" disabled={blocked || !record || !validName} onClick={rename}>{t('Rename saved scenario')}</Button>
        <Button type="button" disabled={blocked || !record || !validName || atLimit} onClick={duplicate}>{t('Duplicate saved scenario')}</Button>
        <Button type="button" disabled={blocked || !record || !stale || atLimit} onClick={() => setReviewRebase(true)}>{t('Review scenario rebase')}</Button>
        <Button type="button" disabled={blocked || !record} onClick={exportRecord}>{t('Export scenario JSON')}</Button>
        <Button type="button" variant="danger" disabled={blocked || !record} onClick={remove}>{t('Delete saved scenario')}</Button>
      </div>
      {rebase && <section aria-label={t('Scenario rebase preview')}>
        <p className="module-disclaimer">{t('Review absolute targets against current observed attributes. Met targets are removed, locks use current values, and missing inputs block rebase. Previous baseline values are not stored.')}</p>
        {rebase.rows.length > 0 && <div className="editor-diff-wrap"><table className="compare-table development-table" aria-label={t('Scenario rebase preview')}>
          <thead><tr><th scope="col">{t('Attributes')}</th><th scope="col">{t('Current')}</th><th scope="col">{t('Previous target')}</th><th scope="col">{t('Proposed')}</th><th scope="col">{t('Source status')}</th></tr></thead>
          <tbody>{rebase.rows.map(row => <tr key={row.key}>
            <th scope="row">{t(ATTRIBUTE_LABELS[row.key])}</th><td>{row.current ?? '—'}</td><td>{row.previousTarget ?? '—'}</td>
            <td>{row.proposed ?? '—'}</td><td>{t(row.status === 'retained' ? 'Target retained' : row.status === 'satisfied' ? 'Target already met' : row.status === 'locked' ? 'Lock current value' : 'Missing input')}</td>
          </tr>)}</tbody>
        </table></div>}
        <div className="save-db-actions">
          <Button type="button" disabled={blocked || !rebase.scenario || !validName || atLimit} onClick={saveRebase}>{t('Save rebased copy')}</Button>
          <Button type="button" variant="quiet" onClick={() => setReviewRebase(false)}>{t('Cancel')}</Button>
        </div>
      </section>}
    </>}
    {notice && <div><p role="status" aria-live="polite">{t(notice)}</p>{nativeStorage && !blocked && (!ready || notice.startsWith('Scenario action') || notice.startsWith('The saved development library changed')) && <Button type="button" variant="quiet" onClick={() => setRetry(n => n + 1)}>{t('Refresh saved scenarios')}</Button>}</div>}
  </section>;
}
