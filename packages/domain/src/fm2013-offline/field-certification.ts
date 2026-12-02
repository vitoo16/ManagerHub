import {
  normalizeOverlayAgainstDatabase,
  summarizeDraftChanges,
  type DraftChangeEntry,
  type SaveDraftOverlay
} from './editor-transactions';
import { FM2013DecodeError, type DecodedSaveDatabase } from './types';

const ENTITY_COLLECTION = {
  player: 'players', staff: 'staff', club: 'clubs', stadium: 'stadiums'
} as const;
const MAX_FIELD_TARGETS = 64;

type EntityKind = keyof typeof ENTITY_COLLECTION;
type FieldValue = number | string;

export interface FieldCertificationTarget {
  readonly entityKind: EntityKind;
  readonly uid: number;
  readonly field: string;
  readonly before: FieldValue;
  readonly after: FieldValue;
}

function invalid(message: string): never {
  throw new FM2013DecodeError('UNSUPPORTED_WRITE_TARGET', message);
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === 'object' && !Array.isArray(value) &&
    (Object.getPrototypeOf(value) === Object.prototype || Object.getPrototypeOf(value) === null);
}

function isFieldValue(value: unknown): value is FieldValue {
  return typeof value === 'number' ? Number.isSafeInteger(value) :
    typeof value === 'string' && value.length > 0 && value.length <= 32;
}

function targetKey(target: Pick<FieldCertificationTarget, 'entityKind' | 'uid' | 'field'>): string {
  return `${target.entityKind}:${target.uid}:${target.field}`;
}

export function parseFieldCertificationTargets(input: unknown): readonly FieldCertificationTarget[] {
  if (!Array.isArray(input) || input.length < 1 || input.length > MAX_FIELD_TARGETS) {
    invalid(`Certification requires one to ${MAX_FIELD_TARGETS} explicit field changes.`);
  }
  const seen = new Set<string>();
  const targets: FieldCertificationTarget[] = [];
  for (const item of input) {
    if (!isRecord(item) || Object.keys(item).length !== 5 ||
        !['entityKind', 'uid', 'field', 'before', 'after'].every(key => Object.hasOwn(item, key)) ||
        typeof item.entityKind !== 'string' || !Object.hasOwn(ENTITY_COLLECTION, item.entityKind) ||
        typeof item.uid !== 'number' || !Number.isSafeInteger(item.uid) || item.uid < 1 ||
        typeof item.field !== 'string' || item.field.length > 64 ||
        !/^[A-Za-z][A-Za-z0-9]*(?:\.[A-Za-z][A-Za-z0-9]*)?$/u.test(item.field) ||
        item.field.split('.').some(key => key === 'constructor' || key === 'prototype') ||
        !isFieldValue(item.before) || !isFieldValue(item.after) ||
        typeof item.before !== typeof item.after || item.before === item.after) {
      invalid('Certification targets require an entity, UID, field and distinct observed scalar values.');
    }
    const target: FieldCertificationTarget = {
      entityKind: item.entityKind as EntityKind, uid: item.uid, field: item.field,
      before: item.before, after: item.after
    };
    const key = targetKey(target);
    if (seen.has(key)) invalid('Certification targets must not duplicate a field.');
    seen.add(key);
    targets.push(target);
  }
  return targets;
}

/** Admit only changes confirmed against the freshly decoded source and the draft validator. */
export function prepareFieldCertificationPlan(database: DecodedSaveDatabase, input: unknown): {
  readonly overlay: SaveDraftOverlay;
  readonly changes: readonly DraftChangeEntry[];
} {
  const targets = parseFieldCertificationTargets(input);
  const candidate: Record<string, Record<number, Record<string, unknown>>> = {
    players: {}, staff: {}, clubs: {}, stadiums: {}
  };
  for (const { entityKind, uid, field, after } of targets) {
    const collection = candidate[ENTITY_COLLECTION[entityKind]]!;
    const patch = collection[uid] ??= Object.create(null) as Record<string, unknown>;
    const [key, nested] = field.split('.') as [string, string?];
    if (nested === undefined) {
      if (Object.hasOwn(patch, key)) invalid('Overlapping certification field paths.');
      patch[key] = after;
    } else {
      const group = patch[key] ??= Object.create(null) as Record<string, unknown>;
      if (!isRecord(group)) invalid('Overlapping certification field paths.');
      group[nested] = after;
    }
  }
  const overlay = normalizeOverlayAgainstDatabase(database, candidate as unknown as SaveDraftOverlay);
  const changes = summarizeDraftChanges(database, overlay);
  const expected = new Map(targets.map(target => [targetKey(target), target]));
  if (changes.length !== targets.length || changes.some(change => {
    const target = expected.get(targetKey(change));
    return !target || target.before !== change.before || target.after !== change.after;
  })) {
    invalid('Certification baseline or normalized fields differ from the reviewed targets. Include all shared-field aliases explicitly.');
  }
  return { overlay, changes };
}
