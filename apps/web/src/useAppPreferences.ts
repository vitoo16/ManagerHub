import { useRef, useState } from 'react';
import { applyPreferences, samePreferences, storeBrowserPreferences, storeNativePreferences,
  type Preferences, type PreferenceStartup } from './preferences';

export function useAppPreferences(startup: PreferenceStartup) {
  const [value, setValue] = useState(startup.value);
  const [legacy, setLegacy] = useState(startup.legacy);
  const [failed, setFailed] = useState(startup.failed);
  const [copying, setCopying] = useState(false);
  // Event handlers may run before React renders again. Keep desired and last
  // acknowledged values separate, and serialize writes after their predecessors.
  const state = useRef({ desired: startup.value, saved: startup.saved, failed: startup.failed,
    legacy: startup.legacy, copying: false, queue: Promise.resolve() });

  function change(next: Preferences) {
    const current = state.current;
    current.desired = next;
    setValue(next);
    void applyPreferences(next);
    if (!startup.desktop) {
      storeBrowserPreferences(next);
    } else if (!current.failed) {
      current.queue = current.queue.then(async () => {
        if (current.failed || (current.saved && samePreferences(current.saved, next))) return;
        try {
          current.saved = await storeNativePreferences(current.saved, next);
        } catch {
          // Stop after a conflict or ambiguous I/O result. Reopen the application
          // to obtain a fresh authoritative snapshot; don't guess or retry a write.
          current.failed = true;
          setFailed(true);
        }
      });
    }
  }

  function update(patch: Partial<Omit<Preferences, 'schema'>>) {
    const current = state.current;
    if (current.legacy || current.copying) return;
    change({ ...current.desired, ...patch });
  }

  function resolveLegacy(copy: boolean) {
    const current = state.current;
    if (!current.legacy || current.copying || current.failed) return;
    const next = copy ? current.legacy : current.desired;
    current.copying = true;
    setCopying(true);
    // Keep controls disabled until the explicit migration/choice is acknowledged.
    // The previous browser keys are never changed, even on a failed copy.
    void storeNativePreferences(null, next).then(saved => {
      current.saved = saved;
      change(saved); // No extra host write: the acknowledged snapshot is already current.
    }).catch(() => {
      current.failed = true;
      setFailed(true);
    }).finally(() => {
      current.legacy = null;
      current.copying = false;
      setLegacy(null);
      setCopying(false);
    });
  }

  return { value, legacy, failed, copying, update, resolveLegacy };
}
