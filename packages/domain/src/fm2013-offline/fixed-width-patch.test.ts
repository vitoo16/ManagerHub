import { describe, expect, it } from 'vitest';
import { FixedWidthPatch } from './fixed-width-patch';

describe('fixed-width save patch boundaries', () => {
  it('writes little-endian values to a new buffer and preserves all gaps and the trailer', () => {
    const original = new Uint8Array(20).fill(0xab);
    const writer = new FixedWidthPatch(original, 12);
    writer.byte(0, 19);
    writer.int16(2, 180);
    writer.uint16(4, 2019);
    writer.int32(8, -500);
    const result = writer.apply();
    expect([...result]).toEqual([19, 171, 180, 0, 227, 7, 171, 171, 12, 254, 255, 255, ...Array(8).fill(171)]);
    expect([...original]).toEqual(Array(20).fill(171));
  });

  it('rejects negative, noninteger, oversized and trailer offsets and unrepresentable values', () => {
    const original = new Uint8Array(20);
    const writer = new FixedWidthPatch(original, 12);
    for (const offset of [-1, 1.5, NaN, 9, 12, 100]) {
      expect(() => writer.int32(offset, 1)).toThrow('encoding bounds');
    }
    expect(() => writer.byte(0, 256)).toThrow('encoding bounds');
    expect(() => writer.int16(0, 32768)).toThrow('encoding bounds');
    expect(() => writer.uint16(0, -1)).toThrow('encoding bounds');
    expect(() => writer.int32(0, 1.5)).toThrow('encoding bounds');
  });

  it('rejects duplicate and intersecting writes before applying any mutation', () => {
    const original = new Uint8Array(20).fill(7);
    const writer = new FixedWidthPatch(original, 12);
    writer.int32(3, 1);
    expect(() => writer.int32(3, 1)).toThrow('Conflicting');
    writer.int16(5, 4);
    expect(() => writer.apply()).toThrow('Overlapping');
    expect([...original]).toEqual(Array(20).fill(7));
  });
});
