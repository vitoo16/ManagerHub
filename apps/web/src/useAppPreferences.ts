import { useRef, useState } from 'react';
import { applyPreferences, restoreBrowserPreferences, samePreferences, storeBrowserPreferences, storeNativePreferences,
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

  function display(next: Preferences) {
    state.current.desired = next;
    setValue(next);
    void applyPreferences(next);
  }

  function change(next: Preferences) {
    const current = state.current;
    display(next);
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
      display(saved);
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

  async function restore(expected: Preferences, next: Preferences): Promise<'restored' | 'stale' | 'failed'> {
    const current = state.current;
    if (current.legacy || current.copying || current.desired !== expected) return 'stale';
    if (current.failed) return 'failed';
    current.copying = true;
    setCopying(true);
    try {
      if (startup.desktop) {
        // Drain ordinary changes before binding the explicit restore to the last acknowledged value.
        await current.queue;
        if (current.failed) return 'failed';
        current.saved = await storeNativePreferences(current.saved, next);
        display(current.saved);
      } else {
        if (!restoreBrowserPreferences(expected, next)) return 'stale';
        display(next);
      }
      return 'restored';
    } catch {
      if (startup.desktop) {
        current.failed = true;
        setFailed(true);
      }
      return 'failed';
    } finally {
      current.copying = false;
      setCopying(false);
    }
  }

  return { value, legacy, failed, copying, update, resolveLegacy, restore };
}
