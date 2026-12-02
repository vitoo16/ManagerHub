import { invoke, isTauri } from '@tauri-apps/api/core';

const CHUNK_BYTES = 1024 * 1024;
const MAX_BYTES = 192 * CHUNK_BYTES + 256;
let nativePending = false;

export type ExportOutcome = 'saved' | 'downloaded' | 'cancelled';
export const NATIVE_EXPORT_SAVED = 'File saved to the selected location.';

/** Distinguish a no-clobber refusal without leaking the selected path. */
export function exportErrorMessage(error: unknown, fallback: string): string {
  return error === 'storage_conflict' ? 'Choose a new filename. Existing files are never replaced.' :
    error === 'invalid_path' ? 'Choose a local CSV or JSON file outside ManagerHub device storage.' : fallback;
}

/** A user-triggered local export. Native cancellation is not an error or a browser download. */
export async function downloadContent(
  content: string | Blob, mimeType: string, filename: string,
  isCurrent: () => boolean = () => true
): Promise<ExportOutcome> {
  if (!isCurrent()) return 'cancelled';
  const native = isTauri();
  if (native && nativePending) throw new Error('An export is already active.');
  const blob = typeof content === 'string' ? new Blob([content], { type: mimeType }) : content;
  if (native) {
    if (!blob.size || blob.size > MAX_BYTES) throw new Error('Export size exceeds the limit.');
    nativePending = true;
    let id: string | null = null;
    let published = false;
    try {
      const response = await invoke<unknown>('begin_native_export', { filename, size: blob.size });
      if (response === null) return 'cancelled';
      if (typeof response !== 'string' || !/^[1-9]\d{0,19}$/u.test(response)) throw new Error('Invalid export receipt.');
      id = response;
      let offset = 0;
      while (offset < blob.size) {
        if (!isCurrent()) return 'cancelled';
        const bytes = await blob.slice(offset, offset + CHUNK_BYTES).arrayBuffer();
        if (!isCurrent()) return 'cancelled';
        const written = await invoke<unknown>('append_native_export', bytes, {
          headers: {'x-managerhub-export-id': id}
        });
        offset += bytes.byteLength;
        if (written !== offset) throw new Error('Invalid export receipt.');
      }
      if (!isCurrent()) return 'cancelled';
      const result = await invoke<unknown>('finish_native_export', { id });
      if (result !== blob.size) throw new Error('Invalid export receipt.');
      published = true;
      return 'saved';
    } finally {
      try {
        if (id !== null && !published) await invoke('abort_native_export', { id });
      } finally { nativePending = false; }
    }
  }
  const url = URL.createObjectURL(blob);
  try {
    const anchor = document.createElement('a');
    anchor.href = url;
    anchor.download = filename;
    anchor.hidden = true;
    document.body.append(anchor);
    try { anchor.click(); } finally { anchor.remove(); }
  } finally {
    window.setTimeout(() => URL.revokeObjectURL(url), 30_000);
  }
  return 'downloaded';
}
