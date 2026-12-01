import { DEVELOPMENT_STORAGE_PREFIX, type DevelopmentBinding } from '@managerhub/domain';

export interface DevelopmentLibrarySnapshot {
  readonly raw: string | null;
  readonly token: string | null;
}
export interface DevelopmentLibraryStorage {
  read: (binding: DevelopmentBinding, current: () => boolean) => Promise<DevelopmentLibrarySnapshot>;
  write: (binding: DevelopmentBinding, raw: string, expected: string | null, current: () => boolean) => Promise<DevelopmentLibrarySnapshot>;
}

export function readBrowserDevelopmentLibrary(binding: DevelopmentBinding): string | null {
  return localStorage.getItem(DEVELOPMENT_STORAGE_PREFIX + binding.scope);
}

// The legacy browser path retains its storage key and compare-before-write behavior.
export const browserDevelopmentStorage: DevelopmentLibraryStorage = {
  read: async (binding, current) => {
    if (!current()) throw new Error('stale_selection');
    const raw = readBrowserDevelopmentLibrary(binding);
    return { raw, token: raw };
  },
  write: async (binding, raw, expected, current) => {
    if (!current()) throw new Error('stale_selection');
    if (readBrowserDevelopmentLibrary(binding) !== expected) throw 'storage_conflict';
    localStorage.setItem(DEVELOPMENT_STORAGE_PREFIX + binding.scope, raw);
    return { raw, token: raw };
  }
};
