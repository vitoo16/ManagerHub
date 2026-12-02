import { type ContinuityCriteria, isContinuityCriteria } from './club-continuity';
import { isContingencyAssumptions, buildLeadershipCandidates, type ContingencyAssumptions } from './matchday';
import { normalizeMatchReviewInput, type MatchReviewInput } from './match-review';
import { isTrainingBenchmark } from './training-focus';
import { localContentSha256 } from './local-content-hash';
import { squadDatasetSha256 } from './squad-plan-library';
import { hasExactKeys, isIsoTimestamp } from './local-record-validation';
import { resolvePlanLineup, type SquadPlanConfig, type SquadPlanKey } from './squad-scenarios';
import type { PlayerDataset } from './player-import';
import type { SquadSolution } from './squad-optimizer';

const SCHEMA = 'managerhub.football-workbench.v1' as const;
const MAX_CHARS = 96_000;
export const MAX_WORKBENCH_RECORDS = 12;
const ID = /^[a-zA-Z0-9-]{1,80}$/u;
const DIGEST = /^[a-f0-9]{64}$/u;

export interface FootballWorkbenchBinding {
  readonly scope: string;
  readonly revision: string;
  readonly starterIds: ReadonlySet<string>;
  readonly leaderIds: ReadonlySet<string>;
}

export interface WorkbenchValues {
  readonly contingency: ContingencyAssumptions;
  readonly leadership: { readonly captainId: string; readonly viceId: string };
  readonly training: number;
  readonly continuity: ContinuityCriteria;
  readonly review: MatchReviewInput;
}

export type WorkbenchKind = keyof WorkbenchValues;
export interface WorkbenchRecord<K extends WorkbenchKind> {
  readonly id: string;
  readonly savedAt: string;
  readonly revision: string;
  readonly value: WorkbenchValues[K];
}

/** Exact source, visible revision, plan and unique XI; no source bytes or hidden fields stored. */
export async function bindFootballWorkbench(dataset: PlayerDataset, plan: SquadPlanConfig, active: SquadPlanKey,
  solution: SquadSolution | null): Promise<FootballWorkbenchBinding> {
  const lineup = resolvePlanLineup(dataset.players, plan, solution);
  if (!lineup || (active !== 'A' && active !== 'B') ||
      (dataset.source === 'decoded_save' && dataset.clubFilterUid == null) ||
      (dataset.source === 'game_export' && (dataset.actualCaAvailable || dataset.potentialAbilityAvailable))) throw new Error('invalid_workbench_context');
  const digest = await squadDatasetSha256(dataset);
  const scope = await localContentSha256(dataset.source === 'decoded_save'
    ? [dataset.source, dataset.saveId, dataset.clubFilterUid, active]
    : [dataset.source, digest, active], 16_384);
  const revision = await localContentSha256([
    digest, dataset.saveEdition ?? null, dataset.saveBuild ?? null, dataset.saveGameDate ?? null,
    active, plan.formation, Object.entries(plan.lockedSlots).sort(([a], [b]) => a.localeCompare(b, 'en')),
    [...plan.excludedPlayerIds].sort(), lineup.map(({ assignment, player }) => [assignment.slot.id, player.id]),
    dataset.players.map(player => [player.id, player.age, player.birthDate ?? null, player.contractExpiresAt ?? null, player.weeklyWageGbp ?? null, player.isLoanedIn ?? null])
  ], 24_000_000);
  const leaders = buildLeadershipCandidates(dataset.players, solution);
  return { scope, revision, starterIds: new Set(lineup.map(entry => entry.player.id)), leaderIds: new Set(leaders?.candidates.map(row => row.id)) };
}

export function footballWorkbenchStorageKey(binding: FootballWorkbenchBinding, kind: WorkbenchKind): string {
  return 'mh.football-workbench.v1:' + binding.scope + ':' + kind;
}

const validators: { [K in WorkbenchKind]: (value: unknown, binding: FootballWorkbenchBinding | null) => WorkbenchValues[K] | null } = {
  contingency: (value, binding) => isContingencyAssumptions(value, binding?.starterIds)
    ? { absentIds: [...value.absentIds], strategy: value.strategy } : null,
  leadership: (value, binding) => {
    if (!hasExactKeys(value, ['captainId', 'viceId']) || typeof value.captainId !== 'string' || typeof value.viceId !== 'string' ||
        value.captainId.length > 2048 || value.viceId.length > 2048 ||
        (value.captainId !== '' && binding !== null && !binding.leaderIds.has(value.captainId)) ||
        (value.viceId !== '' && ((binding !== null && !binding.leaderIds.has(value.viceId)) || value.viceId === value.captainId))) return null;
    return { captainId: value.captainId, viceId: value.viceId };
  },
  training: value => isTrainingBenchmark(value) ? value : null,
  continuity: value => isContinuityCriteria(value) ? { ...value } : null,
  review: normalizeMatchReviewInput
};

function canonicalRecord<K extends WorkbenchKind>(value: unknown, kind: K, binding: FootballWorkbenchBinding): WorkbenchRecord<K> {
  if (!hasExactKeys(value, ['id', 'savedAt', 'revision', 'value']) || typeof value.id !== 'string' || !ID.test(value.id) ||
      !isIsoTimestamp(value.savedAt) || typeof value.revision !== 'string' || !DIGEST.test(value.revision)) throw new Error('invalid_workbench_record');
  const payload = validators[kind](value.value, value.revision === binding.revision ? binding : null);
  if (payload === null) throw new Error('invalid_workbench_record');
  return { id: value.id, savedAt: value.savedAt, revision: value.revision, value: payload };
}

export function decodeFootballWorkbench<K extends WorkbenchKind>(raw: string | null, kind: K,
  binding: FootballWorkbenchBinding): readonly WorkbenchRecord<K>[] {
  if (raw === null) return [];
  if (!raw.length || raw.length > MAX_CHARS) throw new Error('invalid_workbench_library');
  const value: unknown = JSON.parse(raw);
  if (!hasExactKeys(value, ['schema', 'scope', 'kind', 'records']) || value.schema !== SCHEMA ||
      value.scope !== binding.scope || value.kind !== kind || !Array.isArray(value.records) ||
      value.records.length > MAX_WORKBENCH_RECORDS) throw new Error('invalid_workbench_library');
  const records = value.records.map(record => canonicalRecord(record, kind, binding));
  if (new Set(records.map(record => record.id)).size !== records.length) throw new Error('invalid_workbench_library');
  return records;
}

export function encodeFootballWorkbench<K extends WorkbenchKind>(records: readonly WorkbenchRecord<K>[], kind: K,
  binding: FootballWorkbenchBinding): string {
  const raw = JSON.stringify({ schema: SCHEMA, scope: binding.scope, kind, records });
  const validated = decodeFootballWorkbench(raw, kind, binding);
  return JSON.stringify({ schema: SCHEMA, scope: binding.scope, kind, records: validated });
}

export function makeWorkbenchRecord<K extends WorkbenchKind>(kind: K, binding: FootballWorkbenchBinding,
  value: WorkbenchValues[K], id: string, savedAt: string): WorkbenchRecord<K> {
  return canonicalRecord({ id, savedAt, revision: binding.revision, value }, kind, binding);
}

/** Stale records remain visible/removable, but never become current assumptions silently. */
export function restoreWorkbenchRecord<K extends WorkbenchKind>(record: WorkbenchRecord<K>, kind: K,
  binding: FootballWorkbenchBinding): WorkbenchValues[K] {
  if (record.revision !== binding.revision) throw new Error('stale_workbench_record');
  return canonicalRecord(record, kind, binding).value;
}
