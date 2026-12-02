import { invoke } from '@tauri-apps/api/core';
import {
  createBoundScoutShortlist, decodeSavedSquadPlans, nativeSaveScopeDigest, parseBoundScoutShortlist,
  restoreSavedSquadPlans, restoreSavedTacticalScenariosForDigest, squadDatasetSha256, validateScoutShortlistIds,
  SAVED_SQUAD_PLAN_STORAGE_PREFIX, SCOUT_SHORTLIST_STORAGE_PREFIX, TACTICAL_STORAGE_PREFIX,
  type PlayerDataset
} from '@managerhub/domain';
import { createUserArtifactArchive, decodeUserArtifactArchive, type UserArtifactArchive } from '@managerhub/domain/user-artifact-archive';
import type { NativeArtifactKind } from './native-artifact-storage';
import { retryNativeRead, type NativeSourceSelection } from './native-transport';

export type ArtifactBackupStatus = 'available' | 'identical' | 'conflict' | 'restored';
type Source = {native?: NativeSourceSelection; dataset?: PlayerDataset};
const prefixes: Record<NativeArtifactKind, string> = {
  squad_plans: SAVED_SQUAD_PLAN_STORAGE_PREFIX,
  tactical_scenarios: TACTICAL_STORAGE_PREFIX,
  scout_shortlist: SCOUT_SHORTLIST_STORAGE_PREFIX
};

function ensureCurrent(current: () => boolean) {
  if (!current()) throw new Error('stale_selection');
}

async function browserBinding(dataset: PlayerDataset, kind: NativeArtifactKind) {
  const local = await squadDatasetSha256(dataset);
  // The decoded source, not an arbitrary browser roster hash, is the
  // portable native binding. CSV exports retain their own exact roster digest.
  const portable = dataset.source === 'decoded_save' && dataset.saveId
    ? kind === 'scout_shortlist' ? dataset.saveId : await nativeSaveScopeDigest(dataset.saveId, dataset.clubFilterUid ?? null)
    : local;
  return { local, portable, key: prefixes[kind] + local };
}

/** Reuse the existing v1 validators, changing only the binding after verifying
 * the exact decoded source/club or the browser roster and all referenced IDs. */
async function browserRecord(raw: string, dataset: PlayerDataset, kind: NativeArtifactKind, from: string, to: string, local: string) {
  if (kind === 'scout_shortlist') {
    const record = parseBoundScoutShortlist(raw, from);
    return JSON.stringify(createBoundScoutShortlist(to, validateScoutShortlistIds(record.playerIds, dataset), record.savedAt));
  }
  if (kind === 'tactical_scenarios') {
    const record = restoreSavedTacticalScenariosForDigest(raw, from);
    return JSON.stringify({...record, datasetSha256: to});
  }
  const record = decodeSavedSquadPlans(raw);
  if (!record || typeof record !== 'object' || Array.isArray(record) ||
      !('datasetSha256' in record) || record.datasetSha256 !== from) throw new Error('different_player_export');
  const validated = await restoreSavedSquadPlans({...record, datasetSha256: local}, dataset);
  return JSON.stringify({...validated, datasetSha256: to});
}

export async function exportArtifactBackup(source: Source, kind: NativeArtifactKind, current: () => boolean): Promise<string | null> {
  ensureCurrent(current);
  let raw: string | null;
  if (source.native) {
    const received = await retryNativeRead(() => invoke<unknown>('read_native_artifact', {id: source.native!.id, kind}), current);
    if (received !== null && typeof received !== 'string') throw new Error('invalid_native_artifact');
    raw = received;
  } else if (source.dataset) {
    const binding = await browserBinding(source.dataset, kind);
    const saved = localStorage.getItem(binding.key);
    raw = saved === null ? null : await browserRecord(saved, source.dataset, kind, binding.local, binding.portable, binding.local);
  } else throw new Error('invalid_artifact_source');
  ensureCurrent(current);
  return raw === null ? null : createUserArtifactArchive(kind, raw);
}

/** Review and recheck on confirmation. Rust independently checks the envelope,
 * exact revision/scope and membership, then publishes only a missing file. */
export async function reviewArtifactBackup(
  source: Source, kind: NativeArtifactKind, archive: string, reviewed: UserArtifactArchive,
  confirm: boolean, current: () => boolean
): Promise<ArtifactBackupStatus> {
  ensureCurrent(current);
  // Recompute the envelope, including after preview. Never trust a stale receipt.
  const decoded = await decodeUserArtifactArchive(archive, kind);
  if (decoded.sha256 !== reviewed.sha256) throw new Error('invalid_artifact_archive');
  ensureCurrent(current);
  if (source.native) {
    const result = await retryNativeRead(() => invoke<unknown>('review_native_artifact_archive',
      {id: source.native!.id, kind, archive, expectedSha256: confirm ? decoded.sha256 : null}), current);
    ensureCurrent(current);
    if (!result || typeof result !== 'object' || Array.isArray(result) || Object.keys(result).length !== 3 ||
        !('kind' in result) || result.kind !== kind || !('sha256' in result) || result.sha256 !== decoded.sha256 ||
        !('status' in result) || (result.status !== 'available' && result.status !== 'identical' &&
          result.status !== 'conflict' && result.status !== 'restored') ||
        (confirm ? result.status === 'available' : result.status === 'restored')) throw new Error('invalid_native_artifact');
    return result.status;
  }
  if (!source.dataset) throw new Error('invalid_artifact_source');
  const binding = await browserBinding(source.dataset, kind);
  const canonical = await browserRecord(decoded.raw, source.dataset, kind, binding.portable, binding.local, binding.local);
  ensureCurrent(current);
  const existing = localStorage.getItem(binding.key);
  if (existing !== null) {
    const stored = await browserRecord(existing, source.dataset, kind, binding.local, binding.local, binding.local);
    ensureCurrent(current);
    if (localStorage.getItem(binding.key) !== existing) throw 'storage_conflict';
    return stored === canonical ? 'identical' : 'conflict';
  }
  if (!confirm) return 'available';
  // No async gap between the absence check, write and readback in this renderer.
  localStorage.setItem(binding.key, canonical);
  if (localStorage.getItem(binding.key) !== canonical) throw 'storage_conflict';
  return 'restored';
}
