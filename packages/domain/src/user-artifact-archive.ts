import { localTextSha256 } from './local-content-hash';

export const USER_ARTIFACT_ARCHIVE_SCHEMA = 'managerhub.user-artifact-archive.v1' as const;
export type UserArtifactKind = 'squad_plans' | 'tactical_scenarios' | 'scout_shortlist' | 'development_library';
const limits: Record<UserArtifactKind, number> = {
  squad_plans: 12_000, tactical_scenarios: 12_000, scout_shortlist: 5_000,
  development_library: 192_000
};
export const artifactPayloadLimit = (kind: UserArtifactKind) => limits[kind];
export const artifactArchiveLimit = (kind: UserArtifactKind) => limits[kind] * 2 + 512;
export interface UserArtifactArchive {
  readonly schema: typeof USER_ARTIFACT_ARCHIVE_SCHEMA;
  readonly kind: UserArtifactKind;
  readonly raw: string;
  readonly sha256: string;
}

export async function createUserArtifactArchive(kind: UserArtifactKind, raw: string): Promise<string> {
  const sha256 = await localTextSha256(raw, limits[kind]);
  const archive = JSON.stringify({ schema: USER_ARTIFACT_ARCHIVE_SCHEMA, kind, raw, sha256 });
  if (new TextEncoder().encode(archive).length > artifactArchiveLimit(kind)) throw new Error('invalid_artifact_archive');
  return archive;
}

/** Envelope integrity does not establish provenance: consumers must validate
 * the inner schema, exact source binding, membership and local storage conflict. */
export async function decodeUserArtifactArchive(text: string, kind: UserArtifactKind): Promise<UserArtifactArchive> {
  if (!text || new TextEncoder().encode(text).length > artifactArchiveLimit(kind)) throw new Error('invalid_artifact_archive');
  const value: unknown = JSON.parse(text);
  if (!value || typeof value !== 'object' || Array.isArray(value) ||
      Object.keys(value).length !== 4 || !('schema' in value) || value.schema !== USER_ARTIFACT_ARCHIVE_SCHEMA ||
      !('kind' in value) || value.kind !== kind || !('raw' in value) || typeof value.raw !== 'string' ||
      !('sha256' in value) || typeof value.sha256 !== 'string' ||
      await localTextSha256(value.raw, limits[kind]) !== value.sha256) throw new Error('invalid_artifact_archive');
  return {schema: USER_ARTIFACT_ARCHIVE_SCHEMA, kind, raw: value.raw, sha256: value.sha256};
}
