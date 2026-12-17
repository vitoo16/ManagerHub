import { invoke } from '@tauri-apps/api/core';

const reasons = ['invalid_namespace', 'unsupported_entry', 'entry_limit', 'changed', 'unavailable', 'interrupted'] as const;
type BlockReason = typeof reasons[number];
export type RecoveryStatus =
  | { state: 'not_checked' | 'scanning' | 'not_initialized' | 'empty' }
  | { state: 'attention_required'; entries: number }
  | { state: 'blocked'; reason: BlockReason };

export function parseRecoveryStatus(value: unknown): RecoveryStatus {
  if (value && typeof value === 'object' && !Array.isArray(value)) {
    const row = value as Record<string, unknown>;
    const keys = Object.keys(row);
    switch (row.state) {
      case 'not_checked':
      case 'scanning':
      case 'not_initialized':
      case 'empty':
        if (keys.length === 1) return { state: row.state };
        break;
      case 'attention_required':
        if (keys.length === 2 && typeof row.entries === 'number' &&
            Number.isInteger(row.entries) && row.entries >= 1 && row.entries <= 32) {
          return { state: row.state, entries: row.entries };
        }
        break;
      case 'blocked':
        if (keys.length === 2 && typeof row.reason === 'string' && reasons.some(reason => reason === row.reason)) {
          return { state: row.state, reason: row.reason as BlockReason };
        }
        break;
    }
  }
  throw new Error('Malformed native recovery status');
}

export const nativeRecovery = {
  status: () => invoke<unknown>('native_recovery_status').then(parseRecoveryStatus),
  refresh: () => invoke<unknown>('refresh_native_recovery').then(parseRecoveryStatus),
};
