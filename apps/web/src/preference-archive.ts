import { localContentSha256 } from '@managerhub/domain/local-content-hash';
import { isPreferences, type Preferences } from './preferences';

const SCHEMA = 'managerhub.appearance-backup.v1';
export const MAX_PREFERENCE_ARCHIVE_BYTES = 1024;
const INVALID = 'Invalid or incompatible appearance backup.';
const LIMIT = 'Appearance backup exceeds the size limit.';

interface PreferenceArchive {
  readonly schema: typeof SCHEMA;
  readonly preferences: Preferences;
  readonly sha256: string;
}

function bound(raw: string) {
  if (!raw.length || raw.length > MAX_PREFERENCE_ARCHIVE_BYTES ||
      new TextEncoder().encode(raw).byteLength > MAX_PREFERENCE_ARCHIVE_BYTES) throw new Error(LIMIT);
}

export async function createPreferenceArchive(preferences: Preferences): Promise<string> {
  if (!isPreferences(preferences)) throw new Error(INVALID);
  const archive: PreferenceArchive = {
    schema: SCHEMA, preferences, sha256: await localContentSha256(preferences, MAX_PREFERENCE_ARCHIVE_BYTES)
  };
  const raw = JSON.stringify(archive);
  bound(raw);
  return raw;
}

export async function readPreferenceArchive(file: File): Promise<PreferenceArchive> {
  if (file.size > MAX_PREFERENCE_ARCHIVE_BYTES) throw new Error(LIMIT);
  let raw: string;
  let archive: PreferenceArchive;
  try {
    raw = new TextDecoder('utf-8', {fatal:true}).decode(await file.arrayBuffer());
    bound(raw);
    archive = JSON.parse(raw) as PreferenceArchive;
    if (!archive || typeof archive !== 'object' || Object.keys(archive).length !== 3 ||
        archive.schema !== SCHEMA || !isPreferences(archive.preferences) ||
        typeof archive.sha256 !== 'string' || !/^[a-f0-9]{64}$/u.test(archive.sha256) ||
        JSON.stringify(archive) !== raw) throw new Error(INVALID);
  } catch { throw new Error(INVALID); }
  if (await localContentSha256(archive.preferences, MAX_PREFERENCE_ARCHIVE_BYTES) !== archive.sha256) throw new Error(INVALID);
  return archive;
}
