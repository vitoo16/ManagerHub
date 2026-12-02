import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button, Surface } from '@managerhub/ui';
import { downloadContent, exportErrorMessage, NATIVE_EXPORT_SAVED } from '../../download-content';
import { createPreferenceArchive, readPreferenceArchive } from '../../preference-archive';
import { samePreferences, type Preferences } from '../../preferences';
import type { useAppPreferences } from '../../useAppPreferences';

type Preview = { readonly baseline: Preferences; readonly archive: Awaited<ReturnType<typeof readPreferenceArchive>> };

export function AppearanceBackupPanel({preferences}: {preferences: ReturnType<typeof useAppPreferences>}) {
  const {t} = useTranslation();
  const input = useRef<HTMLInputElement>(null);
  const pending = useRef(false);
  const active = useRef(true);
  useEffect(() => { active.current = true; return () => {active.current = false;}; }, []);
  const [working, setWorking] = useState(false);
  const [preview, setPreview] = useState<Preview | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const blocked = preferences.legacy !== null || preferences.copying;
  const stale = preview !== null && preview.baseline !== preferences.value;
  const importBlocked = blocked || preferences.failed;
  const busy = blocked || working;

  function describe(value: Preferences) {
    return t('Theme: {{theme}} · Glass: {{glass}} · Language: {{locale}}', {
      theme: t(value.theme === 'dark' ? 'Dark' : 'Light'),
      glass: t(value.glass === 'on' ? 'On' : 'Off'),
      locale: value.locale === 'vi' ? 'Tiếng Việt' : 'English'
    });
  }

  async function run(action: () => Promise<void>, fallback: string) {
    if (busy || pending.current) return;
    pending.current = true;
    setWorking(true);
    setError(null);
    setNotice(null);
    try { await action(); }
    catch (cause) {
      const message = cause instanceof Error && [
        'Invalid or incompatible appearance backup.', 'Appearance backup exceeds the size limit.'
      ].includes(cause.message) ? cause.message : exportErrorMessage(cause, fallback);
      if (active.current) setError(message);
    } finally {
      pending.current = false;
      if (active.current) setWorking(false);
    }
  }

  function exportArchive() {
    void run(async () => {
      const raw = await createPreferenceArchive(preferences.value);
      const outcome = await downloadContent(raw, 'application/json', 'managerhub-appearance-backup-v1.json', () => active.current);
      if (active.current && outcome === 'saved') setNotice(NATIVE_EXPORT_SAVED);
    }, 'Could not export appearance backup.');
  }

  function choose(file: File) {
    if (importBlocked || busy || pending.current) return;
    setPreview(null);
    const baseline = preferences.value;
    void run(async () => {
      const archive = await readPreferenceArchive(file);
      if (active.current) setPreview({baseline, archive});
    }, 'Invalid or incompatible appearance backup.');
  }

  function confirm() {
    if (!preview || stale || importBlocked || busy) return;
    void run(async () => {
      const result = await preferences.restore(preview.baseline, preview.archive.preferences);
      if (!active.current) return;
      setPreview(null);
      if (result === 'restored') setNotice('Appearance preferences restored.');
      else setError(result === 'stale' ? 'Appearance preferences changed. Reopen ManagerHub and preview the backup again.' :
        'Could not restore appearance preferences. Reopen ManagerHub to check saved settings.');
    }, 'Could not restore appearance preferences. Reopen ManagerHub to check saved settings.');
  }

  return <Surface className="appearance-backup" aria-label={t('Appearance backup')} role="region">
    <div>
      <strong>{t('Appearance backup')}</strong>
      <p>{t('Transfer the current theme, glass effects and language between browser and desktop. No save data is included.')}</p>
    </div>
    <div className="preference-actions">
      <Button disabled={busy} onClick={exportArchive}>{t('Export appearance backup')}</Button>
      <input ref={input} type="file" hidden aria-label={t('Choose appearance backup')} accept=".json" tabIndex={-1}
        disabled={busy || importBlocked} onChange={event => {
          const file = event.currentTarget.files?.[0];
          event.currentTarget.value = '';
          if (file) choose(file);
        }}/>
      <Button disabled={busy || importBlocked} onClick={() => input.current?.click()}>{t('Choose appearance backup')}</Button>
    </div>
    {preview && <div className="appearance-backup__preview">
      <dl>
        <div><dt>{t('Current')}</dt><dd>{describe(preferences.value)}</dd></div>
        <div><dt>{t('From backup')}</dt><dd>{describe(preview.archive.preferences)}</dd></div>
      </dl>
      <p>{t(samePreferences(preferences.value, preview.archive.preferences) ? 'The appearance settings are identical.' :
        'Confirm to replace only the three appearance preferences on this device.')}</p>
      {stale && <p role="alert">{t('Appearance preferences changed. Choose the backup again.')}</p>}
      <div className="preference-actions">
        <Button variant="primary" disabled={busy || importBlocked || stale} onClick={confirm}>{t('Restore appearance preferences')}</Button>
        <Button variant="quiet" disabled={working} onClick={() => {setPreview(null);setError(null);}}>{t('Cancel')}</Button>
      </div>
    </div>}
    {working && <p role="status">{t('Checking appearance backup…')}</p>}
    {error && <p role="alert">{t(error)}</p>}
    {notice && <p role="status">{t(notice)}</p>}
  </Surface>;
}
