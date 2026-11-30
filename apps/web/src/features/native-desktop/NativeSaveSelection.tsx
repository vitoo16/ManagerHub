import { lazy, Suspense, useCallback, useEffect, useRef, useState } from 'react';
import { listen } from '@tauri-apps/api/event';
import { useTranslation } from 'react-i18next';
import { Button, Icon, Surface } from '@managerhub/ui';
import { formatBytes } from '@managerhub/domain/format-bytes';
import { nativeSelection, nativeSelectionError, type NativeSourceSelection } from './native-transport';
import { registerTranslationBundle } from '../../i18n';
import nativeVi from '../../i18n/native-desktop-vi';
import './native-selection.css';

registerTranslationBundle(nativeVi);
const NativeIdentityPreview = lazy(() => import('./NativeIdentityPreview'));

export default function NativeSaveSelection() {
  const { t } = useTranslation();
  const [selected, setSelected] = useState<NativeSourceSelection | null>(null);
  const [busy, setBusy] = useState(false);
  const [previewFor, setPreviewFor] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const pending = useRef(false);
  const revision = useRef(0);
  const mounted = useRef(false);

  const runSelectionOperation = useCallback(async (operation: () => Promise<NativeSourceSelection | null | undefined>) => {
    if (pending.current) return;
    pending.current = true;
    revision.current++;
    setBusy(true);
    setError(null);
    try {
      const result = await operation();
      if (mounted.current && result !== undefined) setSelected(result);
    } catch (err) {
      if (mounted.current) setError(nativeSelectionError(err));
    } finally {
      pending.current = false;
      if (mounted.current) setBusy(false);
    }
  }, []);

  const open = useCallback(() => runSelectionOperation(async () => {
    const result = await nativeSelection.pick();
    return result ?? undefined;
  }), [runSelectionOperation]);

  useEffect(() => {
    mounted.current = true;
    let disposed = false;
    let unlisten: (() => void) | undefined;
    const request = revision.current;
    void nativeSelection.get().then(result => {
      if (!disposed && request === revision.current && !pending.current) setSelected(result);
    }).catch(err => {
      if (!disposed && request === revision.current) setError(nativeSelectionError(err));
    });
    void listen('managerhub-open-requested', () => void open()).then(stop => {
      if (disposed) stop();
      else unlisten = stop;
    }).catch(err => {
      if (!disposed) setError(nativeSelectionError(err));
    });
    return () => {
      disposed = true;
      mounted.current = false;
      unlisten?.();
    };
  }, [open]);

  const close = () => selected && runSelectionOperation(async () => {
    await nativeSelection.close(selected.id);
    return null;
  });

  const attachLanguage = () => selected && runSelectionOperation(async () => {
    const result = await nativeSelection.attachLanguage(selected.id);
    if (result) {
      if (result.id === selected.id || result.source.sha256 !== selected.source.sha256 || !result.source.languageDb) {
        throw new Error('Malformed native language attachment');
      }
      if (mounted.current) setPreviewFor(current => current === selected.id ? result.id : null);
    }
    return result ?? undefined;
  });

  const cancel = async () => {
    try {
      await nativeSelection.cancel();
    } catch (err) {
      if (mounted.current) setError(nativeSelectionError(err));
    }
  };

  return <Surface className="native-save-selection">
    <div className="native-save-selection__head">
      <strong>{t('Native save session')}</strong>
      <Button variant="primary" disabled={busy} onClick={() => void open()}><Icon name="file" size={16}/>{t('Open local .fm')}</Button>
      {busy && <Button variant="quiet" onClick={() => void cancel()}>{t('Cancel')}</Button>}
      {selected && !busy && <Button variant="quiet" onClick={() => void attachLanguage()}>{t(selected.source.languageDb ? 'Replace native language database' : 'Attach native language database')}</Button>}
      {selected && !busy && <Button variant="quiet" onClick={() => void close()}>{t('Close selected file')}</Button>}
    </div>
    <p>{t('The native session supports read-only details for seven entity types. Full module integration is still in progress.')}</p>
    {busy && <p role="status" aria-live="polite">{t('Indexing selected local file…')}</p>}
    {error && <p role="alert">{t(error)}</p>}
    {selected && <div className="native-save-selection__detail" role="status" aria-live="polite">
      <strong>{selected.source.fileName}</strong>
      <span className="native-save-selection__path">{selected.source.path}</span>
      <span>{formatBytes(selected.source.size)} · {t('Archive members: {{count}}', { count: selected.source.memberCount })} · {selected.source.summary?.gameVersion || t('Unknown build')}</span>
      <span>{t('Indexed players: {{players}} · Staff: {{staff}} · Clubs: {{clubs}}', { players: selected.source.database.counts.players, staff: selected.source.database.counts.staff, clubs: selected.source.database.counts.clubs })}</span>
      <span>{t(selected.source.database.checksumVerified ? 'Checksum verified' : 'Structural checksum only; not cryptographically verified')}</span>
      <span>{t('Source file unchanged. Native writing is disabled.')}</span>
      {selected.source.languageDb && <span>{t('Language DB: {{file}} · Language ID {{language}} · Version {{version}}', {
        file: selected.source.languageDb.fileName, language: selected.source.languageDb.languageId, version: selected.source.languageDb.version.toString(16)
      })}</span>}
      {selected.source.managedHumans.length > 0 && <details>
        <summary>{t('Managed humans: {{count}}', { count: selected.source.managedHumans.length })}</summary>
        <ul>{selected.source.managedHumans.map((human, index) => <li key={`${human.personRowId ?? 'summary'}:${index}`}>
          {human.managerName} · {human.clubName}{human.clubUid !== null && ` (${human.clubUid})`}
        </li>)}</ul>
      </details>}
      <div>
        <Button variant="quiet" aria-expanded={previewFor === selected.id} onClick={() => setPreviewFor(current => current === selected.id ? null : selected.id)}>{t(previewFor === selected.id ? 'Hide identity preview' : 'Browse indexed identities')}</Button>
        {previewFor === selected.id && <Suspense fallback={<p role="status">{t('Loading identity page…')}</p>}><NativeIdentityPreview key={selected.id} id={selected.id}/></Suspense>}
      </div>
    </div>}
  </Surface>;
}
