import { useCallback, useEffect, useRef, useState } from 'react';
import { listen } from '@tauri-apps/api/event';
import { useTranslation } from 'react-i18next';
import { Button, Icon, Surface } from '@managerhub/ui';
import { formatBytes } from '@managerhub/domain';
import { nativeSelection, nativeSelectionError, type NativeSourceSelection } from './native-transport';
import { registerTranslationBundle } from '../../i18n';
import nativeVi from '../../i18n/native-desktop-vi';
import './native-selection.css';

registerTranslationBundle(nativeVi);

export default function NativeSaveSelection() {
  const { t } = useTranslation();
  const [selected, setSelected] = useState<NativeSourceSelection | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const pending = useRef(false);
  const revision = useRef(0);
  const mounted = useRef(false);

  const open = useCallback(async () => {
    if (pending.current) return;
    pending.current = true;
    revision.current++;
    setBusy(true);
    setError(null);
    try {
      const result = await nativeSelection.pick();
      if (mounted.current && result) setSelected(result);
    } catch (err) {
      if (mounted.current) setError(nativeSelectionError(err));
    } finally {
      pending.current = false;
      if (mounted.current) setBusy(false);
    }
  }, []);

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

  const close = async () => {
    if (!selected || pending.current) return;
    pending.current = true;
    revision.current++;
    setBusy(true);
    setError(null);
    try {
      await nativeSelection.close(selected.id);
      if (mounted.current) setSelected(null);
    } catch (err) {
      if (mounted.current) setError(nativeSelectionError(err));
    } finally {
      pending.current = false;
      if (mounted.current) setBusy(false);
    }
  };

  const cancel = async () => {
    try {
      await nativeSelection.cancel();
    } catch (err) {
      if (mounted.current) setError(nativeSelectionError(err));
    }
  };

  return <Surface className="native-save-selection">
    <div className="native-save-selection__head">
      <strong>{t('Native file inspection')}</strong>
      <Button variant="primary" disabled={busy} onClick={() => void open()}><Icon name="file" size={16}/>{t('Open local .fm')}</Button>
      {busy && <Button variant="quiet" onClick={() => void cancel()}>{t('Cancel')}</Button>}
      {selected && !busy && <Button variant="quiet" onClick={() => void close()}>{t('Close selected file')}</Button>}
    </div>
    <p>{t('Native inspection is read-only metadata. Use the existing Save Library for the full database during migration.')}</p>
    {busy && <p role="status" aria-live="polite">{t('Inspecting selected local file…')}</p>}
    {error && <p role="alert">{t(error)}</p>}
    {selected && <div className="native-save-selection__detail" role="status" aria-live="polite">
      <strong>{selected.source.fileName}</strong>
      <span className="native-save-selection__path">{selected.source.path}</span>
      <span>{formatBytes(selected.source.size)} · {t('Archive members: {{count}}', { count: selected.source.memberCount })} · {selected.source.summary?.gameVersion || t('Unknown build')}</span>
      <span>{t('No database loaded from native inspection. Source file unchanged.')}</span>
    </div>}
  </Surface>;
}
