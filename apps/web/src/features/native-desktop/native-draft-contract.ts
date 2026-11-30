import presets from '@managerhub/domain/fm2013-draft-presets' with { type: 'json' };
import registry from '@managerhub/domain/fm2013-draft-fields' with { type: 'json' };
import { exactKeys, integer, record, selectionId, signedId } from './native-contract';

export type DraftEntity = keyof typeof registry;
export type DraftValue = number | string;
export type DraftAction = 'undo' | 'redo' | 'discard';
interface FieldSpec { readonly path: string; readonly range: readonly number[] | null; readonly alias?: string; readonly mass?: boolean }
interface DraftKey { readonly kind: DraftEntity; readonly uid: number; readonly field: string }
export interface DraftInput extends DraftKey { readonly value: DraftValue }
export interface DraftField extends DraftInput { readonly original: DraftValue }
export interface DraftChange extends DraftKey { readonly original: DraftValue; readonly before: DraftValue; readonly after: DraftValue }
export interface DraftFields { readonly id: string; readonly kind: DraftEntity; readonly uid: number; readonly fields: readonly DraftField[] }
export interface DraftPreview { readonly id: string; readonly token: string; readonly changes: readonly DraftChange[] }
export interface DraftPage { readonly id: string; readonly total: number; readonly offset: number; readonly changes: readonly DraftField[] }

export type MassEntity = Exclude<DraftEntity, 'stadium'>;
export type PresetId = keyof typeof presets;
export interface BatchScope {
  readonly all: boolean; readonly search: string; readonly clubUid: number | null; readonly maximumAge: number | null;
}
export type BatchRequest =
  | { readonly type: 'mass'; readonly kind: MassEntity; readonly scope: BatchScope; readonly fields: readonly { readonly field: string; readonly value: number }[] }
  | { readonly type: 'preset'; readonly kind: 'player' | 'club'; readonly uid: number; readonly preset: PresetId };
export interface BatchCounts { readonly matched: number; readonly changed: number; readonly unavailable: number; readonly unchanged: number }
export interface BatchPreview { readonly id: string; readonly counts: BatchCounts; readonly preview: DraftPreview | null }
export const presetChoices = (kind: 'player' | 'club') => (Object.keys(presets) as PresetId[])
  .filter(id => kind === 'player' ? presets[id].target === 'player' : presets[id].target !== 'player')
  .map(id => ({ id, label: presets[id].label }));

export function massFields(kind: MassEntity) {
  return Object.keys(registry[kind]).filter(field => {
    const spec = fieldSpec(kind, field);
    return !!spec?.range && !spec.alias && spec.mass !== false;
  });
}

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
function parsePreview(value: unknown, id: string, permits: (change: DraftChange) => boolean): DraftPreview {
  if (!record(value) || !exactKeys(value, ['id', 'token', 'changes']) || !selectionId(id) || value.id !== id || !selectionId(value.token) ||
      !Array.isArray(value.changes) || value.changes.length > 2048) throw malformed();
  for (const item of value.changes) {
    if (!record(item) || !exactKeys(item, ['kind', 'uid', 'field', 'original', 'before', 'after']) || !validKey(item)) throw malformed();
    const spec = fieldSpec(item.kind, item.field)!;
    if (!validValue(spec, item.original, true) || (item.before !== item.original && !validValue(spec, item.before)) ||
        !validValue(spec, item.after) || item.before === item.after || !permits(item as unknown as DraftChange)) throw malformed();
  }
  if (!unique(value.changes as DraftChange[])) throw malformed();
  return value as unknown as DraftPreview;
}

export function parseDraftPreview(value: unknown, id: string, inputs: readonly DraftInput[]): DraftPreview {
  const proposed = new Map(inputs.map(item => [key({ ...item, field: fieldSpec(item.kind, item.field)?.alias ?? item.field }), item.value]));
  return parsePreview(value, id, item => proposed.get(key(item)) === item.after);
}

export function parseBatchPreview(value: unknown, id: string, request: BatchRequest): BatchPreview {
  if (!record(value) || !exactKeys(value, ['id', 'counts', 'preview']) || !selectionId(id) || value.id !== id ||
      !record(value.counts) || !exactKeys(value.counts, ['matched', 'changed', 'unavailable', 'unchanged'])) throw malformed();
  const { matched, changed, unavailable, unchanged } = value.counts;
  if (!integer(matched, 0, 2_147_483_647) || !integer(changed, 0, 2048) || !integer(unavailable, 0, matched) ||
      !integer(unchanged, 0, matched) || matched !== changed + unavailable + unchanged) throw malformed();
  if ((changed === 0) !== (value.preview === null)) throw malformed();
  if (changed > 0) {
    const permits = (item: DraftChange) => {
      if (request.type === 'mass') return item.kind === request.kind && request.fields.some(field => field.field === item.field && field.value === item.after);
      const preset = presets[request.preset];
      const rules = 'use' in preset ? presets[preset.use as PresetId] : preset;
      if (!('rules' in rules) || (preset.target !== 'squad' && item.uid !== request.uid) ||
          item.kind !== (preset.target === 'club' ? 'club' : 'player')) return false;
      return rules.rules.some(rule => rule.field === item.field &&
        (rule.op === 'set' || rule.op === 'raise' ? ('value' in rule && item.after === rule.value && (rule.op !== 'raise' || (typeof item.before === 'number' && item.before < rule.value))) : true));
    };
    const preview = parsePreview(value.preview, id, permits);
    if (new Set(preview.changes.map(item => JSON.stringify([item.kind, item.uid]))).size !== changed) throw malformed();
  }
  return value as unknown as BatchPreview;
}

export function parseDraftPage(value: unknown, id: string, offset: number, limit: number): DraftPage {
  if (!record(value) || !exactKeys(value, ['id', 'offset', 'total', 'changes']) || !selectionId(id) || value.id !== id ||
      !integer(value.total, 0, 20_000) || !integer(offset, 0, value.total) || value.offset !== offset ||
      !integer(limit, 1, 100) || !Array.isArray(value.changes) || value.changes.length !== Math.min(limit, value.total - offset) ||
      !value.changes.every(item => validField(item) && item.original !== item.value) || !unique(value.changes)) throw malformed();
  return value as unknown as DraftPage;
}
