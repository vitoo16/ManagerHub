import { ATTRIBUTE_LABELS } from '@managerhub/domain/player-import';
import type { DecodedPlayerContract, DecodedSavePlayer, DecodedStaffAttributes, DecodedSaveMode, DecodedHiddenPlayingAttributes, DecodedPersonalityAttributes } from '@managerhub/domain/fm2013-offline';
import { HIDDEN_KEYS, PERSONALITY_KEYS, POSITION_KEYS } from '../player-attribute-fields';
import { STAFF_ATTR_KEYS } from '../save-session/staff-attribute-fields';
import { date, exactKeys, integer, record, nullableId, nullableRange, parseDetailEnvelope, parsePage, validNativeIdentity, text, type NativePage, type NativeIdentityQuery, type NativeIdentity } from './native-contract';

export type NativePersonKind = 'player' | 'staff';
type NativeBiography = Pick<DecodedSavePlayer, 'firstName' | 'lastName' | 'commonName' | 'birthDate' |
  'calendarAge' | 'teamType' | 'primaryNationUid' | 'primaryNationName' | 'clubName' | 'birthCityUid' | 'teamUid'>;
interface NativePerson extends NativeBiography {
  readonly identity: NativeIdentity;
  readonly contract: DecodedPlayerContract | null;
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
  'morale' | 'marketValueGbp' | 'intCaps' | 'intGoals' | 'isLoanedIn' | 'parentClubUid' | 'birthCityName' |
  'personTag' | 'fullName' | 'clubShortName' | 'parentClubName'>;
export interface NativeStaffRecord extends NativePerson {
  readonly personTag: 1 | 3 | 9;
  readonly isHuman: boolean;
  readonly private?: NativeStaffPrivate;
  readonly attributes: DecodedStaffAttributes | null;
}
export type NativePersonDetail = { readonly id: string; readonly mode: DecodedSaveMode } & (
  { readonly kind: 'player'; readonly record: NativePlayerRecord } |
  { readonly kind: 'staff'; readonly record: NativeStaffRecord }
);

const commonKeys = ['identity', 'personTag', 'firstName', 'lastName', 'commonName', 'primaryNationName', 'clubName', 'birthDate', 'calendarAge', 'teamType', 'primaryNationUid', 'birthCityUid', 'teamUid', 'contract'];
const playerKeys = [...commonKeys, 'birthCityName', 'positions', 'positionSummary', 'attributes', 'leftFoot', 'rightFoot',
  'heightCm', 'weightKg', 'morale', 'marketValueGbp', 'intCaps', 'intGoals', 'isLoanedIn', 'parentClubUid', 'fullName', 'clubShortName', 'parentClubName'];
const staffKeys = [...commonKeys, 'isHuman', 'attributes'];
const rating = (value: unknown) => integer(value, 1, 20);
const uint8 = (value: unknown) => integer(value, 0, 255);
const money = (value: unknown) => value === null || integer(value, 0, 0x7fffffff);
const ratings = (value: unknown, keys: readonly string[], valid = rating) =>
  record(value) && exactKeys(value, keys) && Object.values(value).every(valid);

const linkedName = (value: unknown, uid: unknown) =>
  value === null || (uid !== null && text(value, 1024) && value.length > 0);

function validContract(value: unknown, clubUid: number | null) {
  return value === null || (record(value) && exactKeys(value, ['clubUid', 'clubName', 'weeklyWageGbp', 'expiresAt', 'joinedAt', 'isLoan', 'jobType', 'squadNumber']) &&
    value.clubUid === clubUid && linkedName(value.clubName, clubUid) && money(value.weeklyWageGbp) && date(value.expiresAt) && date(value.joinedAt) && typeof value.isLoan === 'boolean' &&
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
      !text(row.firstName, 1024) || !text(row.lastName, 1024) ||
      (row.commonName !== null && (!text(row.commonName, 1024) || !row.commonName.trim())) ||
      !linkedName(row.primaryNationName, row.primaryNationUid) || !linkedName(row.clubName, row.identity.clubUid) ||
      !validContract(row.contract, row.identity.clubUid)) throw error();
  const keys = kind === 'player' ? playerKeys : staffKeys;
  if (!exactKeys(row, mode === 'editor' ? [...keys, 'private'] : keys) ||
      (mode === 'editor' && !validPrivate(row.private, kind))) throw error();
  if (kind === 'player') {
    if ((row.personTag !== 2 && row.personTag !== 3) || !text(row.fullName, 1024) ||
        !linkedName(row.clubShortName, row.identity.clubUid) || !linkedName(row.parentClubName, row.parentClubUid) ||
        (row.birthCityName !== null && (!text(row.birthCityName, 1024) || row.birthCityUid === null)) || !ratings(row.positions, POSITION_KEYS) || !text(row.positionSummary, 128) ||
        !ratings(row.attributes, Object.keys(ATTRIBUTE_LABELS)) || !rating(row.leftFoot) || !rating(row.rightFoot) ||
        !nullableRange(row.heightCm, 120, 230) || !nullableRange(row.weightKg, 40, 140) ||
        !uint8(row.morale) || !money(row.marketValueGbp) || !uint8(row.intCaps) || !uint8(row.intGoals) ||
        typeof row.isLoanedIn !== 'boolean' || !nullableId(row.parentClubUid)) throw error();
  } else if (kind === 'staff') {
    if ((row.personTag !== 1 && row.personTag !== 3 && row.personTag !== 9) || row.isHuman !== (row.personTag === 9) ||
        (row.attributes !== null && !ratings(row.attributes, STAFF_ATTR_KEYS.map(field => field.key)))) throw error();
  } else throw error();
  return value as unknown as NativePersonDetail;
}

type NativePersonListCommon = Pick<DecodedSavePlayer, 'calendarAge' | 'primaryNationUid' | 'primaryNationName' | 'clubName'> & {
  readonly identity: NativeIdentity;
  readonly weeklyWageGbp: number | null;
  readonly contractExpiresAt: string | null;
};
type NativePlayerListRow = NativePersonListCommon & Pick<DecodedSavePlayer, 'positionSummary' | 'marketValueGbp' |
  'isLoanedIn' | 'parentClubUid' | 'parentClubName' | 'squadNumber'> & { readonly personKind: 'player' };
type NativeStaffListRow = NativePersonListCommon & { readonly personKind: 'staff'; readonly isHuman: boolean; readonly jobType: number | null };
export type NativePersonListRow = NativePlayerListRow | NativeStaffListRow;
export type NativePersonPage = NativePage<NativePersonListRow>;

const personListCommonKeys = ['identity', 'personKind', 'calendarAge', 'primaryNationUid', 'primaryNationName',
  'clubName', 'weeklyWageGbp', 'contractExpiresAt'];
const playerListKeys = [...personListCommonKeys, 'positionSummary', 'marketValueGbp', 'isLoanedIn',
  'parentClubUid', 'parentClubName', 'squadNumber'];
const staffListKeys = [...personListCommonKeys, 'isHuman', 'jobType'];

function personListIdentity(value: unknown, kind: NativePersonKind): NativeIdentity | null {
  if (!record(value) || !validNativeIdentity(value.identity) || value.personKind !== kind ||
      !nullableRange(value.calendarAge, 0, 350) || !nullableId(value.primaryNationUid) ||
      !linkedName(value.primaryNationName, value.primaryNationUid) || !linkedName(value.clubName, value.identity.clubUid) ||
      !money(value.weeklyWageGbp) || !date(value.contractExpiresAt)) return null;
  if (kind === 'player') {
    if (!exactKeys(value, playerListKeys) || !text(value.positionSummary, 128) ||
        !money(value.marketValueGbp) || typeof value.isLoanedIn !== 'boolean' || !nullableId(value.parentClubUid) ||
        !linkedName(value.parentClubName, value.parentClubUid) ||
        (!value.isLoanedIn && value.parentClubUid !== null) || !nullableRange(value.squadNumber, 1, 99)) return null;
  } else if (!exactKeys(value, staffListKeys) || typeof value.isHuman !== 'boolean' ||
      !nullableRange(value.jobType, 0, 255)) return null;
  return value.identity;
}

/** This list projection is public in both modes; no ability or hidden member is admissible. */
export function parseNativePersonPage(value: unknown, id: string, kind: NativePersonKind, offset: number, limit: number,
  query: NativeIdentityQuery): NativePersonPage {
  if (kind !== 'player' && kind !== 'staff') throw new Error('Invalid native person kind');
  return parsePage<NativePersonListRow>(value, id, kind, offset, limit, query, item => personListIdentity(item, kind));
}
