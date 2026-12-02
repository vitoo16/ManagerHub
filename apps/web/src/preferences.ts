import { invoke, isTauri } from '@tauri-apps/api/core';
import type { AppLocale } from './i18n';
import { resolveLocale, setAppLocale } from './i18n';

export interface Preferences {
  readonly schema: 'managerhub.preferences.v1';
  readonly theme: 'dark' | 'light';
  readonly glass: 'on' | 'off';
  readonly locale: AppLocale;
}

export interface PreferenceStartup {
  readonly desktop: boolean;
  readonly value: Preferences;
  readonly saved: Preferences | null;
  readonly legacy: Preferences | null;
  readonly failed: boolean;
}

function defaults(): Preferences {
  return { schema: 'managerhub.preferences.v1', theme: 'dark', glass: 'on',
    locale: resolveLocale(null, typeof navigator !== 'undefined' ? navigator.language : undefined) };
}

const BROWSER_KEYS = ['mh-theme', 'mh-glass', 'mh-locale'] as const;

function browserKey(key: string): string | null {
  try { return localStorage.getItem(key); } catch { return null; }
}

// Only used by the web app or after the host confirms device settings are absent.
function legacyPreferences(): Preferences | null {
  return fromBrowserKeys(BROWSER_KEYS.map(browserKey));
}

function fromBrowserKeys([theme, glass, locale]: readonly (string | null)[]): Preferences | null {
  const validTheme = theme === 'dark' || theme === 'light';
  const validGlass = glass === 'on' || glass === 'off';
  const validLocale = locale === 'en' || locale === 'vi';
  if (!validTheme && !validGlass && !validLocale) return null;
  const fallback = defaults();
  return { ...fallback, theme: validTheme ? theme : fallback.theme,
    glass: validGlass ? glass : fallback.glass, locale: validLocale ? locale : fallback.locale };
}

export function isPreferences(value: unknown): value is Preferences {
  if (!value || typeof value !== 'object') return false;
  const record = value as Record<string, unknown>;
  return Object.keys(record).length === 4 &&
    record.schema === 'managerhub.preferences.v1' &&
    (record.theme === 'dark' || record.theme === 'light') &&
    (record.glass === 'on' || record.glass === 'off') &&
    (record.locale === 'en' || record.locale === 'vi');
}

export function samePreferences(a: Preferences, b: Preferences): boolean {
  return a.schema === b.schema && a.theme === b.theme && a.glass === b.glass && a.locale === b.locale;
}

export async function loadPreferences(): Promise<PreferenceStartup> {
  const desktop = isTauri();
  const value = defaults();
  if (!desktop) return { desktop, value: legacyPreferences() ?? value, saved: null, legacy: null, failed: false };
  try {
    const saved: unknown = await invoke('read_native_preferences');
    if (saved === null) return { desktop, value, saved, legacy: legacyPreferences(), failed: false };
    if (!isPreferences(saved)) throw new Error('Invalid native preferences');
    return { desktop, value: saved, saved, legacy: null, failed: false };
  } catch {
    // A failed read is not absence. Never fall back to a legacy copy or overwrite the record.
    return { desktop, value, saved: null, legacy: null, failed: true };
  }
}

export async function applyPreferences(value: Preferences): Promise<void> {
  document.documentElement.dataset.theme = value.theme;
  document.documentElement.dataset.glass = value.glass;
  await setAppLocale(value.locale);
}

export function storeBrowserPreferences(value: Preferences): void {
  try {
    const values = [value.theme, value.glass, value.locale];
    BROWSER_KEYS.forEach((key, index) => localStorage.setItem(key, values[index]!));
  } catch { /* Keep in-memory appearance when browser storage is restricted. */ }
}

/** An explicit import must not report success for a restricted or stale browser store.
 * The legacy three-key format is retained; rollback is best effort, not a cross-tab transaction.
 */
export function restoreBrowserPreferences(expected: Preferences, value: Preferences): boolean {
  const read = () => BROWSER_KEYS.map(key => localStorage.getItem(key));
  const baseline = read();
  if (!samePreferences(fromBrowserKeys(baseline) ?? defaults(), expected)) return false;
  const next = [value.theme, value.glass, value.locale];
  try {
    BROWSER_KEYS.forEach((key, index) => localStorage.setItem(key, next[index]!));
    if (!read().every((item, index) => item === next[index])) throw new Error('Unverified browser preferences');
    return true;
  } catch (cause) {
    for (const [index, key] of BROWSER_KEYS.entries()) {
      try {
        // Never roll back a value that no longer matches this attempted write.
        if (localStorage.getItem(key) !== next[index]) continue;
        const previous = baseline[index];
        if (previous == null) localStorage.removeItem(key);
        else localStorage.setItem(key, previous);
      } catch { /* A restricted store cannot guarantee rollback. Reload to inspect it. */ }
    }
    throw cause;
  }
}

export async function storeNativePreferences(expected: Preferences | null, value: Preferences): Promise<Preferences> {
  const saved: unknown = await invoke('write_native_preferences', { expected, value });
  if (!isPreferences(saved) || !samePreferences(saved, value)) throw new Error('Unverified native preferences');
  return saved;
}
