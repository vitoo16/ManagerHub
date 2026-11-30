import { ATTRIBUTE_LABELS } from '@managerhub/domain/player-import';
import type { DecodedPlayerContract, DecodedSavePlayer, DecodedStaffAttributes, DecodedSaveMode, DecodedHiddenPlayingAttributes, DecodedPersonalityAttributes } from '@managerhub/domain/fm2013-offline';
import { HIDDEN_KEYS, PERSONALITY_KEYS, POSITION_KEYS } from '../player-attribute-fields';
import { STAFF_ATTR_KEYS } from '../save-session/staff-attribute-fields';
import { date, exactKeys, integer, record, nullableId, nullableRange, parseDetailEnvelope, text, type NativeIdentity } from './native-contract';

export type NativePersonKind = 'player' | 'staff';
type NativeBiography = Pick<DecodedSavePlayer, 'birthDate' | 'calendarAge' | 'teamType' | 'primaryNationUid' | 'birthCityUid' | 'teamUid'>;
type NativeContract = Omit<DecodedPlayerContract, 'clubUid' | 'clubName'>;
interface NativePerson extends NativeBiography {
  readonly identity: NativeIdentity;
  readonly contract: NativeContract | null;
}
interface PrivateReputations {
  readonly homeReputation: number;
  readonly currentReputation: number;
  readonly worldReputation: number;
}
interface NativePlayerPrivate extends PrivateReputations {
  readonly actualCa: number;
  readonly potentialAbility: number;
  readonly hiddenPlaying: DecodedHiddenPlayingAttributes;
  readonly personality: DecodedPersonalityAttributes | null;
}
interface NativeStaffPrivate extends PrivateReputations {
  readonly staffCa: number;
  readonly staffPa: number;
}
export type NativePlayerRecord = NativePerson & { readonly private?: NativePlayerPrivate } & Pick<DecodedSavePlayer,
  'positions' | 'positionSummary' | 'attributes' | 'leftFoot' | 'rightFoot' | 'heightCm' | 'weightKg' |
  'morale' | 'marketValueGbp' | 'intCaps' | 'intGoals' | 'isLoanedIn' | 'parentClubUid' | 'birthCityName'>;
export interface NativeStaffRecord extends NativePerson {
  readonly isHuman: boolean;
  readonly private?: NativeStaffPrivate;
  readonly attributes: DecodedStaffAttributes | null;
}
export type NativePersonDetail = { readonly id: string; readonly mode: DecodedSaveMode } & (
  { readonly kind: 'player'; readonly record: NativePlayerRecord } |
  { readonly kind: 'staff'; readonly record: NativeStaffRecord }
);

const commonKeys = ['identity', 'birthDate', 'calendarAge', 'teamType', 'primaryNationUid', 'birthCityUid', 'teamUid', 'contract'];
const playerKeys = [...commonKeys, 'birthCityName', 'positions', 'positionSummary', 'attributes', 'leftFoot', 'rightFoot',
  'heightCm', 'weightKg', 'morale', 'marketValueGbp', 'intCaps', 'intGoals', 'isLoanedIn', 'parentClubUid'];
const staffKeys = [...commonKeys, 'isHuman', 'attributes'];
const rating = (value: unknown) => integer(value, 1, 20);
const uint8 = (value: unknown) => integer(value, 0, 255);
const money = (value: unknown) => value === null || integer(value, 0, 0x7fffffff);
const ratings = (value: unknown, keys: readonly string[], valid = rating) =>
  record(value) && exactKeys(value, keys) && Object.values(value).every(valid);

function validContract(value: unknown) {
  return value === null || (record(value) && exactKeys(value, ['weeklyWageGbp', 'expiresAt', 'joinedAt', 'isLoan', 'jobType', 'squadNumber']) &&
    money(value.weeklyWageGbp) && date(value.expiresAt) && date(value.joinedAt) && typeof value.isLoan === 'boolean' &&
    uint8(value.jobType) && nullableRange(value.squadNumber, 1, 99));
}

const reputationKeys = ['homeReputation', 'currentReputation', 'worldReputation'];
const signedRaw = (value: unknown) => integer(value, -32768, 32767);

function validPrivate(value: unknown, kind: NativePersonKind) {
  if (!record(value) || !reputationKeys.every(key => signedRaw(value[key]))) return false;
  if (kind === 'staff') return exactKeys(value, [...reputationKeys, 'staffCa', 'staffPa']) &&
    signedRaw(value.staffCa) && signedRaw(value.staffPa);
  return exactKeys(value, [...reputationKeys, 'actualCa', 'potentialAbility', 'hiddenPlaying', 'personality']) &&
    signedRaw(value.actualCa) && signedRaw(value.potentialAbility) &&
    ratings(value.hiddenPlaying, HIDDEN_KEYS.map(field => field.key)) &&
    (value.personality === null || ratings(value.personality, PERSONALITY_KEYS.map(field => field.key), uint8));
}

/** Mode is the expected session projection, never a requested per-record permission. */
export function parseNativePerson(value: unknown, id: string, kind: NativePersonKind, uid: number, mode: DecodedSaveMode): NativePersonDetail {
  const error = () => new Error('Malformed native person detail');
  const row = parseDetailEnvelope(value, id, kind, uid, mode);
  if (!row || !date(row.birthDate) ||
      !nullableRange(row.calendarAge, 0, 350) || !nullableRange(row.teamType, 0, 255) || !nullableId(row.primaryNationUid) || !nullableId(row.birthCityUid) || !nullableId(row.teamUid) ||
      !validContract(row.contract)) throw error();
  const keys = kind === 'player' ? playerKeys : staffKeys;
  if (!exactKeys(row, mode === 'editor' ? [...keys, 'private'] : keys) ||
      (mode === 'editor' && !validPrivate(row.private, kind))) throw error();
  if (kind === 'player') {
    if ((row.birthCityName !== null && (!text(row.birthCityName, 1024) || row.birthCityUid === null)) || !ratings(row.positions, POSITION_KEYS) || !text(row.positionSummary, 128) ||
        !ratings(row.attributes, Object.keys(ATTRIBUTE_LABELS)) || !rating(row.leftFoot) || !rating(row.rightFoot) ||
        !nullableRange(row.heightCm, 120, 230) || !nullableRange(row.weightKg, 40, 140) ||
        !uint8(row.morale) || !money(row.marketValueGbp) || !uint8(row.intCaps) || !uint8(row.intGoals) ||
        typeof row.isLoanedIn !== 'boolean' || !nullableId(row.parentClubUid)) throw error();
  } else if (kind === 'staff') {
    if (typeof row.isHuman !== 'boolean' ||
        (row.attributes !== null && !ratings(row.attributes, STAFF_ATTR_KEYS.map(field => field.key)))) throw error();
  } else throw error();
  return value as unknown as NativePersonDetail;
}
