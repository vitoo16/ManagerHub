import { ATTRIBUTE_LABELS } from '@managerhub/domain/player-import';
import type { DecodedPlayerContract, DecodedSavePlayer, DecodedStaffAttributes } from '@managerhub/domain/fm2013-offline';
import { POSITION_KEYS } from '../player-attribute-fields';
import { STAFF_ATTR_KEYS } from '../save-session/staff-attribute-fields';
import { date, exactKeys, integer, record, selectionId, signedId, text, validNativeIdentity, type NativeIdentity } from './native-contract';

export type NativePersonKind = 'player' | 'staff';
type NativeBiography = Pick<DecodedSavePlayer, 'birthDate' | 'calendarAge' | 'teamType' | 'primaryNationUid' | 'birthCityUid' | 'teamUid'>;
type NativeContract = Omit<DecodedPlayerContract, 'clubUid' | 'clubName'>;
interface NativePerson extends NativeBiography {
  readonly identity: NativeIdentity;
  readonly contract: NativeContract | null;
}
export type NativePlayerRecord = NativePerson & Pick<DecodedSavePlayer,
  'positions' | 'positionSummary' | 'attributes' | 'leftFoot' | 'rightFoot' | 'heightCm' | 'weightKg' |
  'morale' | 'marketValueGbp' | 'intCaps' | 'intGoals' | 'isLoanedIn' | 'parentClubUid'>;
export interface NativeStaffRecord extends NativePerson {
  readonly isHuman: boolean;
  readonly attributes: DecodedStaffAttributes | null;
}
export type NativePersonDetail = { readonly id: string } & (
  { readonly kind: 'player'; readonly record: NativePlayerRecord } |
  { readonly kind: 'staff'; readonly record: NativeStaffRecord }
);

const commonKeys = ['identity', 'birthDate', 'calendarAge', 'teamType', 'primaryNationUid', 'birthCityUid', 'teamUid', 'contract'];
const playerKeys = [...commonKeys, 'positions', 'positionSummary', 'attributes', 'leftFoot', 'rightFoot',
  'heightCm', 'weightKg', 'morale', 'marketValueGbp', 'intCaps', 'intGoals', 'isLoanedIn', 'parentClubUid'];
const staffKeys = [...commonKeys, 'isHuman', 'attributes'];
const rating = (value: unknown) => integer(value, 1, 20);
const uint8 = (value: unknown) => integer(value, 0, 255);
const nullableId = (value: unknown) => value === null || signedId(value);
const money = (value: unknown) => value === null || integer(value, 0, 0x7fffffff);
const nullableRange = (value: unknown, min: number, max: number) => value === null || integer(value, min, max);
const ratings = (value: unknown, keys: readonly string[]) =>
  record(value) && exactKeys(value, keys) && Object.values(value).every(rating);

function validContract(value: unknown) {
  return value === null || (record(value) && exactKeys(value, ['weeklyWageGbp', 'expiresAt', 'joinedAt', 'isLoan', 'jobType', 'squadNumber']) &&
    money(value.weeklyWageGbp) && date(value.expiresAt) && date(value.joinedAt) && typeof value.isLoan === 'boolean' &&
    uint8(value.jobType) && nullableRange(value.squadNumber, 1, 99));
}

/** Only the public native projection is accepted: extra data, even a private:null member, is rejected. */
export function parseNativePerson(value: unknown, id: string, kind: NativePersonKind, uid: number): NativePersonDetail {
  const error = () => new Error('Malformed native person detail');
  if (!selectionId(id) || !signedId(uid) || !record(value) || !exactKeys(value, ['id', 'kind', 'record']) ||
      value.id !== id || value.kind !== kind || !record(value.record)) throw error();
  const row = value.record;
  if (!validNativeIdentity(row.identity) || row.identity.uid !== uid || !date(row.birthDate) ||
      !nullableRange(row.calendarAge, 0, 350) || !nullableRange(row.teamType, 0, 255) || !nullableId(row.primaryNationUid) || !nullableId(row.birthCityUid) || !nullableId(row.teamUid) ||
      !validContract(row.contract)) throw error();
  if (kind === 'player') {
    if (!exactKeys(row, playerKeys) || !ratings(row.positions, POSITION_KEYS) || !text(row.positionSummary, 128) ||
        !ratings(row.attributes, Object.keys(ATTRIBUTE_LABELS)) || !rating(row.leftFoot) || !rating(row.rightFoot) ||
        !nullableRange(row.heightCm, 120, 230) || !nullableRange(row.weightKg, 40, 140) ||
        !uint8(row.morale) || !money(row.marketValueGbp) || !uint8(row.intCaps) || !uint8(row.intGoals) ||
        typeof row.isLoanedIn !== 'boolean' || !nullableId(row.parentClubUid)) throw error();
  } else if (kind === 'staff') {
    if (!exactKeys(row, staffKeys) || typeof row.isHuman !== 'boolean' ||
        (row.attributes !== null && !ratings(row.attributes, STAFF_ATTR_KEYS.map(field => field.key)))) throw error();
  } else throw error();
  return value as unknown as NativePersonDetail;
}
