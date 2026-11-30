import type {
  DecodedSaveMode, DecodedSaveClub, DecodedSaveCompetition, DecodedSaveNation, DecodedSaveStadium, DecodedSaveTeam
} from '@managerhub/domain/fm2013-offline';
import { count, exactKeys, integer, nullableId, nullableRange, parseDetailEnvelope, signedId, text, type NativeEntityKind, type NativeIdentity } from './native-contract';
import { parseNativePerson, type NativePersonDetail, type NativePersonKind } from './native-person-contract';

type NativeOrganizationKind = Exclude<NativeEntityKind, NativePersonKind>;
type IdentityRecord = { readonly identity: NativeIdentity };
type NativeRecord<T, K extends keyof T> = IdentityRecord & Omit<T, 'uid' | 'rowId' | K>;
type NativeClub = NativeRecord<DecodedSaveClub, 'fullName'>;
type NativeTeam = NativeRecord<DecodedSaveTeam, 'ownerClubUid' | 'ownerClubName'>;
type NativeStadium = NativeRecord<DecodedSaveStadium, 'customName'>;
type NativeNation = NativeRecord<DecodedSaveNation, 'fullName'>;
type NativeCompetition = NativeRecord<DecodedSaveCompetition, 'customName'>;
interface OrganizationRecords {
  club: NativeClub;
  team: NativeTeam;
  stadium: NativeStadium;
  nation: NativeNation;
  competition: NativeCompetition;
}
export type NativeOrganizationDetail = {
  [K in NativeOrganizationKind]: { readonly id: string; readonly mode: DecodedSaveMode; readonly kind: K; readonly record: OrganizationRecords[K] }
}[NativeOrganizationKind];
export type NativeEntityDetail = NativePersonDetail | NativeOrganizationDetail;

type Validator = (value: unknown) => boolean;
const name: Validator = value => text(value, 1024);
const nullableName: Validator = value => value === null || name(value);
const rating: Validator = value => nullableRange(value, 1, 20);
const uint8: Validator = value => integer(value, 0, 255);
const int16: Validator = value => integer(value, -32768, 32767);
const nullableInt16: Validator = value => value === null || int16(value);
const coordinate = (limit: number): Validator => value => value === null ||
  (typeof value === 'number' && Number.isFinite(value) && Math.abs(value) <= limit);
const provenance: Validator = value => value === 'decoded_save' || value === 'lang_db' || value === 'not_stored_in_save';
const peopleCounts = { playerCount: count, staffCount: count };
const validators = {
  club: {
    shortName: name, sixLetterName: name, nickname: name, nationUid: nullableId, nationName: nullableName,
    cityUid: nullableId, cityName: nullableName, yearFounded: value => nullableRange(value, 1800, 2100),
    trainingFacilities: rating, youthFacilities: rating, youthCoaching: rating, youthRecruitment: rating,
    professionalStatus: uint8, financeType: value => value === 'basic' || value === 'full' || value === 'none',
    balanceGbp: nullableId, transferBudgetGbp: nullableId, transferBudgetSeasonGbp: nullableId,
    weeklyWageBillGbp: nullableId, weeklyWageBudgetGbp: nullableId,
    primaryStadiumUid: nullableId, primaryCompUid: nullableId, firstTeamReputation: nullableInt16, ...peopleCounts
  },
  team: {
    isNationalTeam: value => typeof value === 'boolean', teamType: uint8, reputation: int16,
    compUid: nullableId, stadiumUid: nullableId, managerPersonUid: nullableId
  },
  stadium: {
    nameProvenance: provenance, capacity: signedId, seatingCapacity: signedId, expansionCapacity: signedId,
    ownerClubUid: nullableId, ownerClubName: nullableName, cityUid: nullableId, cityName: nullableName,
    latitude: coordinate(90), longitude: coordinate(180)
  },
  nation: { shortName: name, clubCount: count, ...peopleCounts },
  competition: {
    nameProvenance: provenance, shortName: nullableName, teamCount: count,
    sampleClubs: value => Array.isArray(value) && value.length <= 6 && value.every(name) && new Set(value).size === value.length
  }
} satisfies { [K in NativeOrganizationKind]: Record<Exclude<keyof OrganizationRecords[K], 'identity'>, Validator> };

export function parseNativeEntity(value: unknown, id: string, kind: NativeEntityKind, uid: number, mode: DecodedSaveMode = 'realism'): NativeEntityDetail {
  if (kind === 'player' || kind === 'staff') return parseNativePerson(value, id, kind, uid, mode);
  const row = parseDetailEnvelope(value, id, kind, uid, mode);
  const fields = validators[kind];
  if (!row || !fields || !exactKeys(row, ['identity', ...Object.keys(fields)]) ||
      !Object.entries(fields).every(([key, validate]) => validate(row[key]))) {
    throw new Error('Malformed native entity detail');
  }
  const identity = row.identity as NativeIdentity;
  if ((kind === 'competition' || kind === 'stadium') &&
      (row.nameProvenance === 'not_stored_in_save') !== (identity.name === null)) {
    throw new Error('Malformed native entity detail');
  }
  if ((kind === 'club' || kind === 'stadium') && row.cityUid === null && row.cityName !== null ||
      kind === 'competition' && (row.nameProvenance === 'lang_db') !== (row.shortName !== null)) {
    throw new Error('Malformed native entity detail');
  }
  if (kind === 'club') {
    const budgets = [row.transferBudgetGbp, row.transferBudgetSeasonGbp, row.weeklyWageBillGbp, row.weeklyWageBudgetGbp];
    if ((row.financeType === 'none') !== (row.balanceGbp === null) ||
        !budgets.every(budget => (budget !== null) === (row.financeType === 'full'))) {
      throw new Error('Malformed native entity detail');
    }
  }
  return value as NativeEntityDetail;
}
