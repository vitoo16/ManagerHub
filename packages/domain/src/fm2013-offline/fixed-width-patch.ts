import { FM2013DecodeError } from './types';

type Encoding = 'u8' | 'i16' | 'u16' | 'i32';
const WIDTH: Readonly<Record<Encoding, number>> = { u8: 1, i16: 2, u16: 2, i32: 4 };
const RANGE: Readonly<Record<Encoding, readonly [number, number]>> = {
  u8: [0, 255], i16: [-32768, 32767], u16: [0, 65535], i32: [-2147483648, 2147483647]
};

/** A bounded fixed-width edit plan. No writes are permitted into the integrity trailer. */
export class FixedWidthPatch {
  private readonly writes = new Map<number, { readonly encoding: Encoding; readonly value: number }>();
  private readonly original: Uint8Array;
  private readonly payloadEnd: number;

  constructor(original: Uint8Array, payloadEnd: number) {
    if (!Number.isSafeInteger(payloadEnd) || payloadEnd < 0 || payloadEnd > original.length) {
      throw new FM2013DecodeError('CORRUPT_DATABASE', 'Invalid fixed-width payload boundary.');
    }
    this.original = original;
    this.payloadEnd = payloadEnd;
  }

  private add(offset: number, encoding: Encoding, value: number): void {
    const width = WIDTH[encoding];
    const [min, max] = RANGE[encoding];
    if (!Number.isSafeInteger(offset) || offset < 0 || offset > this.payloadEnd - width ||
        !Number.isSafeInteger(value) || value < min || value > max) {
      throw new FM2013DecodeError('CORRUPT_DATABASE', 'Fixed-width edit is outside its payload or encoding bounds.');
    }
    if (this.writes.has(offset)) {
      throw new FM2013DecodeError('CORRUPT_DATABASE', 'Conflicting fixed-width edit offsets.');
    }
    this.writes.set(offset, { encoding, value });
  }

  byte(offset: number, value: number): void { this.add(offset, 'u8', value); }
  int16(offset: number, value: number): void { this.add(offset, 'i16', value); }
  uint16(offset: number, value: number): void { this.add(offset, 'u16', value); }
  int32(offset: number, value: number): void { this.add(offset, 'i32', value); }

  apply(): Uint8Array {
    const entries = [...this.writes].sort(([a], [b]) => a - b);
    let end = 0;
    for (const [offset, { encoding }] of entries) {
      if (offset < end) throw new FM2013DecodeError('CORRUPT_DATABASE', 'Overlapping fixed-width edit ranges.');
      end = offset + WIDTH[encoding];
    }
    const copy = new Uint8Array(this.original);
    const view = new DataView(copy.buffer, copy.byteOffset, copy.byteLength);
    for (const [offset, { encoding, value }] of entries) {
      switch (encoding) {
        case 'u8': view.setUint8(offset, value); break;
        case 'i16': view.setInt16(offset, value, true); break;
        case 'u16': view.setUint16(offset, value, true); break;
        case 'i32': view.setInt32(offset, value, true); break;
      }
    }
    return copy;
  }
}
