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

function browserKey(key: string): string | null {
  try { return localStorage.getItem(key); } catch { return null; }
}

// Only used by the web app or after the host confirms device settings are absent.
function legacyPreferences(): Preferences | null {
  const theme = browserKey('mh-theme');
  const glass = browserKey('mh-glass');
  const locale = browserKey('mh-locale');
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
    localStorage.setItem('mh-theme', value.theme);
    localStorage.setItem('mh-glass', value.glass);
    localStorage.setItem('mh-locale', value.locale);
  } catch { /* Keep in-memory appearance when browser storage is restricted. */ }
}

export async function storeNativePreferences(expected: Preferences | null, value: Preferences): Promise<Preferences> {
  const saved: unknown = await invoke('write_native_preferences', { expected, value });
  if (!isPreferences(saved) || !samePreferences(saved, value)) throw new Error('Unverified native preferences');
  return saved;
}
