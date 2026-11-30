import { invoke } from '@tauri-apps/api/core';

import { parseNativePage, parseNativeSelection, type NativeEntityKind } from './native-contract';
import type { NativePersonKind } from './native-person-contract';
export type { NativeSourceSelection } from './native-contract';

export const nativeSelection = {
  get: () => invoke<unknown>('selected_save').then(parseNativeSelection),
  pick: () => invoke<unknown>('pick_save').then(parseNativeSelection),
  page: (id: string, kind: NativeEntityKind, offset: number, limit: number) =>
    invoke<unknown>('query_native_identities', { id, kind, offset, limit }).then(value => parseNativePage(value, id, kind, offset, limit)),
  person: async (id: string, kind: NativePersonKind, uid: number) => {
    const { parseNativePerson } = await import('./native-person-contract');
    return parseNativePerson(await invoke<unknown>('query_native_person', { id, kind, uid }), id, kind, uid);
  },
  close: (id: string) => invoke<void>('close_selected', { id }),
  cancel: () => invoke<void>('cancel_selection')
};

export function nativeSelectionError(error: unknown): string {
  if (error === 'busy') return 'Another native file operation is in progress.';
  if (error === 'cancelled') return 'Native file selection was cancelled.';
  if (error === 'invalid_path') return 'Select a regular local .fm file without symbolic links.';
  if (error === 'source_changed') return 'The file changed during inspection. Select it again.';
  if (error === 'invalid_query') return 'The native record request is invalid.';
  if (error === 'stale_selection') return 'The selected file has changed. Reopen the selection.';
  if (typeof error === 'object' && error !== null && 'decode' in error) {
    switch (error.decode) {
      case 'size_limit_exceeded': return 'The save exceeds the native inspection size limit.';
      case 'invalid_signature':
      case 'unsupported_container': return 'This file is not a supported AFE v4 container.';
      case 'unsupported_db_version': return 'This FM2013 database schema is not supported by the native reader.';
      case 'missing_game_db': return 'The save does not contain a game database.';
      case 'corrupt_directory':
      case 'corrupt_member':
      case 'corrupt_database':
      case 'tampered_checksum': return 'The save failed native structural validation.';
    }
  }
  return 'Native file inspection failed. Reopen the selection.';
}
