import rawCatalog from '../fm2013-draft-presets.json' with { type: 'json' };
import { isoToSiDate } from './binary-reader';

type Value = number | string;
type Read = (field: string) => Value | null | undefined;
interface Guard { readonly field: string; readonly min?: number; readonly max?: number }
type Rule = { readonly field: string; readonly when?: Guard } & (
  { readonly op: 'set' | 'raise'; readonly value: number } |
  { readonly op: 'copy'; readonly from: string } |
  { readonly op: 'extend'; readonly years: number }
);
interface Preset {
  readonly target: 'player' | 'squad' | 'club';
  readonly label: string;
  readonly when?: Guard;
  readonly rules?: readonly Rule[];
  readonly use?: keyof typeof rawCatalog;
}
const catalogue: Readonly<Record<keyof typeof rawCatalog, Preset>> = rawCatalog as typeof rawCatalog & Readonly<Record<keyof typeof rawCatalog, Preset>>;
const matches = (guard: Guard | undefined, read: Read) => {
  if (!guard) return true;
  const value = read(guard.field);
  return typeof value === 'number' && (guard.min === undefined || value >= guard.min) && (guard.max === undefined || value <= guard.max);
};

function extend(expiry: string, gameDate: string | null, years: number): string | null {
  if (!isoToSiDate(expiry)) return null;
  const anchor = gameDate && isoToSiDate(gameDate) && gameDate > expiry ? gameDate : expiry;
  const year = Number(anchor.slice(0, 4)) + years;
  let next = String(year) + anchor.slice(4);
  if (!isoToSiDate(next) && anchor.endsWith('-02-29')) next = year + '-02-28';
  return isoToSiDate(next) ? next : null;
}

/** Transitional browser adapter for the same preset rules consumed by the Rust core. */
export function proposePreset(id: keyof typeof rawCatalog, read: Read, gameDate: string | null = null) {
  const spec = catalogue[id];
  const preset = spec.use ? catalogue[spec.use] : spec;
  const values: [string, Value][] = [];
  if (!matches(preset.when, read)) return values;
  for (const rule of preset.rules ?? []) {
    if (!matches(rule.when, read)) continue;
    const current = read(rule.field);
    if (current == null) continue;
    let value: Value | null | undefined;
    switch (rule.op) {
      case 'set': value = rule.value; break;
      case 'raise': value = typeof current === 'number' && current < rule.value ? rule.value : null; break;
      case 'copy': value = read(rule.from); break;
      case 'extend': value = typeof current === 'string' ? extend(current, gameDate, rule.years) : null; break;
    }
    if (value != null) values.push([rule.field, value]);
  }
  return values;
}
