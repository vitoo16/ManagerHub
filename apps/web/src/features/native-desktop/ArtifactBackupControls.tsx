import { useEffect, useId, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '@managerhub/ui';
import type { PlayerDataset } from '@managerhub/domain';
import { artifactArchiveLimit, decodeUserArtifactArchive, type UserArtifactArchive } from '@managerhub/domain/user-artifact-archive';
import { downloadContent, exportErrorMessage, NATIVE_EXPORT_SAVED } from '../../download-content';
import { registerTranslationBundle } from '../../i18n';
import vi from '../../i18n/artifact-backup-vi';
import type { NativeSourceSelection } from './native-contract';
import type { NativeArtifactKind } from './native-artifact-storage';
import { exportArtifactBackup, reviewArtifactBackup, type ArtifactBackupStatus } from './artifact-backup';
import './artifact-backup.css';

registerTranslationBundle(vi);
type Preview = { raw: string; archive: UserArtifactArchive; status: ArtifactBackupStatus; scope: unknown; savedAt: string };

export default function ArtifactBackupControls({kind, native, dataset, disabled, onBusyChange}: {
  kind: NativeArtifactKind;
  native?: NativeSourceSelection;
  dataset?: PlayerDataset;
  disabled: boolean;
  onBusyChange: (busy: boolean) => void;
}) {
  const {t} = useTranslation();
  const inputId = useId();
  const scope = native?.id ?? dataset;
  const latest = useRef(scope);
  latest.current = scope;
  const mounted = useRef(false);
  const pending = useRef(false);
  const [open, setOpen] = useState(false);
  const [preview, setPreview] = useState<Preview | null>(null);
  const [notice, setNotice] = useState<{key: string; scope: unknown} | null>(null);
  useEffect(() => { mounted.current = true; return () => { mounted.current = false; }; }, []);
  const visible = preview?.scope === scope ? preview : null;
  const source = {native, dataset};

  const run = async (action: (current: () => boolean) => Promise<void>, fallback: string) => {
    if (disabled || pending.current || !mounted.current) return;
    pending.current = true;
    onBusyChange(true);
    setNotice(null);
    const current = () => mounted.current && latest.current === scope;
    try { await action(current); }
    catch (error) {
      if (current()) setNotice({key: exportErrorMessage(error, fallback), scope});
    } finally {
      pending.current = false;
      if (mounted.current) onBusyChange(false);
    }
  };
  const backup = () => run(async current => {
    const raw = await exportArtifactBackup(source, kind, current);
    if (!current()) return;
    if (raw === null) { setNotice({key:'No saved artifact to back up. Save it locally first.', scope}); return; }
    const result = await downloadContent(raw, 'application/json;charset=utf-8', 'managerhub-' + kind.replaceAll('_','-') + '-backup-v1.json', current);
    if (current() && result !== 'cancelled') setNotice({key:result === 'saved' ? NATIVE_EXPORT_SAVED : 'Artifact backup prepared.', scope});
  }, 'Could not export the artifact backup. Saved data is unchanged.');
  const choose = (file?: File) => run(async current => {
    setPreview(null);
    if (!file) return;
    if (file.size > artifactArchiveLimit(kind)) throw new Error('invalid_artifact_archive');
    const raw = await file.text();
    const archive = await decodeUserArtifactArchive(raw, kind);
    if (!current()) return;
    const status = await reviewArtifactBackup(source, kind, raw, archive, false, current);
    const record: unknown = JSON.parse(archive.raw);
    if (!record || typeof record !== 'object' || !('savedAt' in record) || typeof record.savedAt !== 'string') throw new Error('invalid_artifact_archive');
    if (current()) setPreview({raw, archive, status, scope, savedAt: record.savedAt});
  }, 'Backup rejected. Select a valid backup for this exact source and scope.');
  const confirm = () => run(async current => {
    if (!visible || visible.status !== 'available') return;
    const status = await reviewArtifactBackup(source, kind, visible.raw, visible.archive, true, current);
    if (!current()) return;
    setPreview({...visible, status});
  }, 'Could not import the backup. Saved data was not replaced; review the library again.');

  return <details className="artifact-backup-controls" open={open} onToggle={event => setOpen(event.currentTarget.open)}>
    <summary>{t('Artifact backup')}</summary>
    {open && <>
    <p className="module-disclaimer">{t('Back up saved assumptions, not current edits or game data. Import checks the exact source and never replaces a different saved record.')}</p>
    <div className="artifact-backup-actions">
      <Button variant="quiet" disabled={disabled} onClick={() => void backup()}>{t('Export artifact backup')}</Button>
      <label className="editor-field" htmlFor={inputId}><span>{t('Choose artifact backup')}</span>
        <input id={inputId} type="file" accept=".json,application/json" disabled={disabled} onChange={event => {
          const file = event.currentTarget.files?.[0];
          event.currentTarget.value = '';
          void choose(file);
        }}/></label>
    </div>
    {visible && <div role="status" aria-live="polite">
      <p>{t(visible.status === 'available' ? 'Backup verified. One saved record can be imported.' :
        visible.status === 'identical' ? 'This saved record already exists; nothing needs to change.' :
        visible.status === 'conflict' ? 'A different saved record already exists. Nothing will be overwritten.' :
        'Backup imported. Use Restore to apply it to the current workspace.')}</p>
      <p>{t('Backup saved at: {{timestamp}}', {timestamp: visible.savedAt})}</p>
      <p>{t('SHA-256')}: <span title={visible.archive.sha256}>{visible.archive.sha256.slice(0,12)}…</span></p>
      <div className="artifact-backup-actions">
        {visible.status === 'available' && <Button disabled={disabled} onClick={() => void confirm()}>{t('Confirm backup import')}</Button>}
        <Button variant="quiet" disabled={disabled} onClick={() => setPreview(null)}>{t('Close backup preview')}</Button>
      </div>
    </div>}
    {notice && notice.scope === scope && <p role="status">{t(notice.key)}</p>}
    </>}
  </details>;
}
