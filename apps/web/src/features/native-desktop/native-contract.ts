// Bounded view of the Rust source-selection contract, not a decoded database.
export interface NativeSourceSelection {
  readonly id: string;
  readonly source: {
    readonly path: string;
    readonly fileName: string;
    readonly size: number;
    readonly sha256: string;
    readonly compressed: boolean;
    readonly memberCount: number;
    readonly summary: {
      readonly databaseLabel: string;
      readonly gameVersion: string;
      readonly gameDate: string | null;
    } | null;
    readonly writeCapability: false;
  };
}

const record = (value: unknown): value is Record<string, unknown> =>
  typeof value === 'object' && value !== null && !Array.isArray(value);

const exactKeys = (value: Record<string, unknown>, keys: readonly string[]) =>
  Object.keys(value).length === keys.length && keys.every(key => Object.hasOwn(value, key));

const text = (value: unknown, maximum: number): value is string =>
  typeof value === 'string' && value.length <= maximum;

const integer = (value: unknown, minimum: number, maximum: number): value is number =>
  typeof value === 'number' && Number.isSafeInteger(value) && value >= minimum && value <= maximum;

/** Reject unexpected fields, malformed payloads and any write-capable response. */
export function parseNativeSelection(value: unknown): NativeSourceSelection | null {
  if (value === null) return null;
  if (!record(value) || !exactKeys(value, ['id', 'source']) || typeof value.id !== 'string' ||
      !/^[1-9][0-9]{0,19}$/u.test(value.id) || !record(value.source)) {
    throw new Error('Malformed native selection');
  }
  const source = value.source;
  if (!exactKeys(source, ['path', 'fileName', 'size', 'sha256', 'compressed', 'memberCount', 'summary', 'writeCapability']) ||
      !text(source.path, 32767) || !source.path || !text(source.fileName, 255) || !source.fileName ||
      !integer(source.size, 1, 256 * 1024 * 1024) || typeof source.sha256 !== 'string' ||
      !/^[a-f0-9]{64}$/u.test(source.sha256) || typeof source.compressed !== 'boolean' ||
      !integer(source.memberCount, 1, 10000) || source.writeCapability !== false) {
    throw new Error('Malformed native source');
  }
  const summary = source.summary;
  if (summary !== null && (!record(summary) || !exactKeys(summary, ['databaseLabel', 'gameVersion', 'gameDate']) ||
      !text(summary.databaseLabel, 512) || !text(summary.gameVersion, 128) ||
      (summary.gameDate !== null && (typeof summary.gameDate !== 'string' ||
        !/^\d{4}-\d{2}-\d{2}$/u.test(summary.gameDate))))) {
    throw new Error('Malformed native save summary');
  }
  return value as unknown as NativeSourceSelection;
}
