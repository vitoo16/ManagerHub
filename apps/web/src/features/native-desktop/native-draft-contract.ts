import registry from '@managerhub/domain/fm2013-draft-fields' with { type: 'json' };
import { exactKeys, integer, record, selectionId, signedId } from './native-contract';

export type DraftEntity = keyof typeof registry;
export type DraftValue = number | string;
export type DraftAction = 'undo' | 'redo' | 'discard';
interface FieldSpec { readonly path: string; readonly range: readonly number[] | null; readonly alias?: string }
interface DraftKey { readonly kind: DraftEntity; readonly uid: number; readonly field: string }
export interface DraftInput extends DraftKey { readonly value: DraftValue }
export interface DraftField extends DraftInput { readonly original: DraftValue }
export interface DraftChange extends DraftKey { readonly original: DraftValue; readonly before: DraftValue; readonly after: DraftValue }
export interface DraftFields { readonly id: string; readonly kind: DraftEntity; readonly uid: number; readonly fields: readonly DraftField[] }
export interface DraftPreview { readonly id: string; readonly token: string; readonly changes: readonly DraftChange[] }
export interface DraftPage { readonly id: string; readonly total: number; readonly offset: number; readonly changes: readonly DraftField[] }

export const isDraftEntity = (kind: unknown): kind is DraftEntity => typeof kind === 'string' && Object.hasOwn(registry, kind);
export function fieldSpec(kind: DraftEntity, field: string): FieldSpec | undefined {
  const fields: Readonly<Record<string, FieldSpec>> = registry[kind];
  return Object.hasOwn(fields, field) ? fields[field] : undefined;
}
const key = (item: DraftKey) => JSON.stringify([item.kind, item.uid, item.field]);
function validKey(value: Record<string, unknown>): value is Record<string, unknown> & DraftKey {
  if (!isDraftEntity(value.kind) || !signedId(value.uid) || typeof value.field !== 'string') return false;
  const spec = fieldSpec(value.kind, value.field);
  return !!spec && !spec.alias;
}
function validValue(spec: FieldSpec, value: unknown, source = false): value is DraftValue {
  return spec.range === null ? typeof value === 'string' && /^\d{4}-\d{2}-\d{2}$/u.test(value) :
    source ? signedId(value) : integer(value, spec.range[0]!, spec.range[1]!);
}
function validField(value: unknown): value is DraftField {
  if (!record(value) || !exactKeys(value, ['kind', 'uid', 'field', 'original', 'value']) || !validKey(value)) return false;
  const spec = fieldSpec(value.kind, value.field)!;
  return validValue(spec, value.original, true) &&
    (value.value === value.original || validValue(spec, value.value));
}
function unique<T extends DraftKey>(items: readonly T[]) { return new Set(items.map(key)).size === items.length; }
const malformed = () => new Error('Malformed native draft response');

export function parseDraftFields(value: unknown, id: string, kind: DraftEntity, uid: number): DraftFields {
  if (!record(value) || !exactKeys(value, ['id', 'kind', 'uid', 'fields']) || !selectionId(id) || value.id !== id ||
      value.kind !== kind || value.uid !== uid || !isDraftEntity(kind) || !signedId(uid) || !Array.isArray(value.fields) ||
      value.fields.length > Object.keys(registry[kind]).length || !value.fields.every(item => validField(item) && item.kind === kind && item.uid === uid) ||
      !unique(value.fields as DraftField[])) throw malformed();
  return value as unknown as DraftFields;
}
export function parseDraftPreview(value: unknown, id: string, inputs: readonly DraftInput[]): DraftPreview {
  if (!record(value) || !exactKeys(value, ['id', 'token', 'changes']) || !selectionId(id) || value.id !== id || !selectionId(value.token) ||
      !Array.isArray(value.changes) || value.changes.length > Math.min(inputs.length, 2048)) throw malformed();
  const proposed = new Map(inputs.map(item => [key({ ...item, field: fieldSpec(item.kind, item.field)?.alias ?? item.field }), item.value]));
  for (const item of value.changes) {
    if (!record(item) || !exactKeys(item, ['kind', 'uid', 'field', 'original', 'before', 'after']) || !validKey(item)) throw malformed();
    const spec = fieldSpec(item.kind, item.field)!;
    if (!validValue(spec, item.original, true) || (item.before !== item.original && !validValue(spec, item.before)) ||
        !validValue(spec, item.after) || item.before === item.after || proposed.get(key(item)) !== item.after) throw malformed();
  }
  if (!unique(value.changes as DraftChange[])) throw malformed();
  return value as unknown as DraftPreview;
}
export function parseDraftPage(value: unknown, id: string, offset: number, limit: number): DraftPage {
  if (!record(value) || !exactKeys(value, ['id', 'offset', 'total', 'changes']) || !selectionId(id) || value.id !== id ||
      !integer(value.total, 0, 20_000) || !integer(offset, 0, value.total) || value.offset !== offset ||
      !integer(limit, 1, 100) || !Array.isArray(value.changes) || value.changes.length !== Math.min(limit, value.total - offset) ||
      !value.changes.every(item => validField(item) && item.original !== item.value) || !unique(value.changes)) throw malformed();
  return value as unknown as DraftPage;
}
