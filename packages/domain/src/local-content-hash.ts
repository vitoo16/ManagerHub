/** Browser-local content binding. No network or raw source persistence. */
export async function localContentSha256(payload: unknown, maximumBytes: number): Promise<string> {
  return localTextSha256(JSON.stringify(payload),maximumBytes);
}

/** Exact UTF-8 binding without reserializing an already encoded record. */
export async function localTextSha256(raw: string, maximumBytes: number): Promise<string> {
  const bytes = new TextEncoder().encode(raw);
  if (bytes.byteLength === 0 || bytes.byteLength > maximumBytes || !globalThis.crypto?.subtle) {
    throw new Error('content_hash_unavailable');
  }
  const hash = new Uint8Array(await globalThis.crypto.subtle.digest('SHA-256', bytes));
  return Array.from(hash, byte => byte.toString(16).padStart(2, '0')).join('');
}

/** Compact mode-independent binding of the exact native source and optional managed club. */
export function nativeSaveScopeDigest(sourceSha256: string, clubUid: number | null): Promise<string> {
  if (!/^[a-f0-9]{64}$/u.test(sourceSha256) || (clubUid !== null && !Number.isInteger(clubUid))) throw new Error('invalid_native_source');
  return localContentSha256({source:'native-save',sourceSha256,clubUid},256);
}
