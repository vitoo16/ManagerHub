import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '@managerhub/ui';
import { nativeRecovery, type RecoveryStatus } from './native-recovery';

const blockedLabels = {
  invalid_namespace: 'Recovery directory is not a regular native namespace.',
  unsupported_entry: 'Recovery inventory contains an unsupported entry.',
  entry_limit: 'Recovery inventory exceeds its inspection limit.',
  changed: 'Recovery inventory changed during inspection.',
  unavailable: 'Recovery inventory could not be accessed.',
  interrupted: 'Recovery inventory inspection was interrupted.',
} as const;

export default function NativeRecoveryStatus() {
  const { t } = useTranslation();
  const [attempt, setAttempt] = useState(0);
  const [status, setStatus] = useState<RecoveryStatus | null>(null);
  const [pending, setPending] = useState(true);

  useEffect(() => {
    let disposed = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let remaining = 20;
    const read = async (refresh: boolean) => {
      try {
        const result = await (refresh ? nativeRecovery.refresh() : nativeRecovery.status());
        if (disposed) return;
        setStatus(result);
        if ((result.state === 'scanning' || result.state === 'not_checked') && remaining-- > 0) {
          // Cached status only; the renderer never starts recurring disk scans.
          timer = setTimeout(() => void read(false), 500);
        } else {
          setPending(false);
        }
      } catch {
        if (!disposed) {
          setStatus({ state: 'blocked', reason: 'unavailable' });
          setPending(false);
        }
      }
    };
    void read(attempt > 0);
    return () => {
      disposed = true;
      if (timer !== undefined) clearTimeout(timer);
    };
  }, [attempt]);

  const label = () => {
    if (!status || status.state === 'not_checked' || status.state === 'scanning') return t(pending ? 'Checking native recovery inventory…' : 'Recovery inspection has not finished. Check again for an update.');
    switch (status.state) {
      case 'not_initialized': return t('No native recovery inventory has been initialized.');
      case 'empty': return t('No entries observed in the native recovery directory.');
      case 'attention_required': return t('Unverified recovery entries: {{count}}. Retain them for review.', { count: status.entries });
      case 'blocked': return t(blockedLabels[status.reason]);
    }
  };

  return <section aria-label={t('Native recovery inventory')} className="native-recovery-status">
    <div className="native-save-selection__head">
      <strong>{t('Native recovery inventory')}</strong>
      <Button variant="quiet" disabled={pending} onClick={() => {
        setPending(true);
        setStatus(null);
        setAttempt(value => value + 1);
      }}>{t('Refresh recovery inventory')}</Button>
    </div>
    <p role="status">{label()}</p>
    <p>{t('Read-only observation only. No save is verified safe by this check; original-save writing and recovery remain disabled.')}</p>
  </section>;
}
