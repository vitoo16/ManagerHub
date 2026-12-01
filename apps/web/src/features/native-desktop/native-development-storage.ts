import { invoke } from '@tauri-apps/api/core';
import { decodeDevelopmentLibrary, MAX_DEVELOPMENT_JSON, type DevelopmentBinding } from '@managerhub/domain';
import type { DevelopmentLibrarySnapshot, DevelopmentLibraryStorage } from '../development-library-storage';
import { retryNativeRead } from './native-transport';

const digest = (value: unknown): value is string => typeof value === 'string' && /^[a-f0-9]{64}$/u.test(value);
function bounded(raw: string): boolean {
  return raw.length > 0 && raw.length <= MAX_DEVELOPMENT_JSON &&
    new TextEncoder().encode(raw).length <= MAX_DEVELOPMENT_JSON * 3;
}
async function parse(value: unknown, binding: DevelopmentBinding): Promise<DevelopmentLibrarySnapshot> {
  if (typeof value !== 'object' || value === null || Array.isArray(value) || Object.keys(value).length !== 4 ||
      !('scope' in value) || value.scope !== binding.scope || !('revision' in value) || value.revision !== binding.revision ||
      !('raw' in value) || !('token' in value)) throw new Error('invalid_native_development_library');
  if (value.raw === null && value.token === null) return { raw: null, token: null };
  if (typeof value.raw !== 'string' || !bounded(value.raw) || !digest(value.token)) throw new Error('invalid_native_development_library');
  decodeDevelopmentLibrary(value.raw, binding);
  const bytes = new TextEncoder().encode(value.raw);
  const hash = new Uint8Array(await crypto.subtle.digest('SHA-256', bytes));
  if (Array.from(hash, byte => byte.toString(16).padStart(2, '0')).join('') !== value.token) throw new Error('invalid_native_development_library');
  return { raw: value.raw, token: value.token };
}

export function nativeDevelopmentStorage(id: string, uid: number): DevelopmentLibraryStorage {
  const checked = async (operation: () => Promise<unknown>, binding: DevelopmentBinding, current: () => boolean) => {
    const snapshot = await parse(await retryNativeRead(operation, current), binding);
    if (!current()) throw new Error('stale_selection');
    return snapshot;
  };
  return {
    read: (binding, current) => checked(() => invoke('read_native_development_library', { id, uid }), binding, current),
    write: async (binding, raw, expected, current) => {
      if (!bounded(raw) || (expected !== null && !digest(expected))) throw new Error('invalid_native_development_library');
      const library = decodeDevelopmentLibrary(raw, binding);
      const snapshot = await checked(() => invoke('write_native_development_library', {
        id, uid, revision: binding.revision, expected, raw
      }), binding, current);
      // Canonical Rust object-key order may differ, but no record content may change.
      const actual = decodeDevelopmentLibrary(snapshot.raw, binding);
      const canonical = (value: typeof library) => JSON.stringify(value, (_key, item: unknown) =>
        item && typeof item === 'object' && !Array.isArray(item)
          ? Object.fromEntries(Object.entries(item).sort(([a], [b]) => a < b ? -1 : a > b ? 1 : 0)) : item);
      if (snapshot.raw === null || canonical(actual) !== canonical(library)) throw new Error('invalid_native_development_library');
      return snapshot;
    }
  };
}
