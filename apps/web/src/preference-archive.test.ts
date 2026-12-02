import { afterEach, describe, expect, it, vi } from 'vitest';
import { createPreferenceArchive, readPreferenceArchive, MAX_PREFERENCE_ARCHIVE_BYTES } from './preference-archive';
import { restoreBrowserPreferences, type Preferences } from './preferences';

const current: Preferences = {schema:'managerhub.preferences.v1', theme:'dark', glass:'on', locale:'en'};
const restored: Preferences = {...current, theme:'light', glass:'off', locale:'vi'};
const file = (raw: string | Uint8Array<ArrayBuffer>) => new File([raw], 'appearance.json', {type:'application/json'});

describe('portable appearance archive', () => {
  it('roundtrips exactly the three preferences and no other information', async () => {
    const raw = await createPreferenceArchive(restored);
    const parsed = await readPreferenceArchive(file(raw));
    expect(parsed).toEqual({schema:'managerhub.appearance-backup.v1', preferences:restored, sha256:expect.stringMatching(/^[a-f0-9]{64}$/)});
    expect(raw.length).toBeLessThan(MAX_PREFERENCE_ARCHIVE_BYTES);
  });

  it('rejects bad checksum, versions, invalid enums, extra and duplicate fields', async () => {
    const raw = await createPreferenceArchive(restored);
    for (const invalid of [
      raw.replace('"light"', '"dark"'),
      raw.replace('appearance-backup.v1', 'appearance-backup.v2'),
      raw.replace('preferences.v1', 'preferences.v2'),
      raw.replace('"vi"', '"fr"'),
      raw.replace('"light"', '"blue"'),
      raw.replace('"glass":"off"', '"glass":"off","path":"secret"'),
      raw.replace('"glass":"off"', '"glass":"on","glass":"off"'),
      raw.replace('"preferences":', '"save":{},"preferences":'),
      raw.replace('"sha256":', '"sha256":"invalid","sha256":'),
      '{}', 'null', '[]', ''
    ]) await expect(readPreferenceArchive(file(invalid))).rejects.toThrow('Invalid or incompatible appearance backup.');
    await expect(createPreferenceArchive({...restored, extra:'secret'} as Preferences)).rejects.toThrow('Invalid');
    await expect(readPreferenceArchive(file(new Uint8Array([0xff])))).rejects.toThrow('Invalid');
    await expect(readPreferenceArchive(file('x'.repeat(MAX_PREFERENCE_ARCHIVE_BYTES + 1)))).rejects.toThrow('size limit');
  });
});

describe('explicit browser preference restore', () => {
  const keys = ['mh-theme','mh-glass','mh-locale'];
  function storage(failKey?: string) {
    const items = new Map<string,string>([[keys[0]!,current.theme],[keys[1]!,current.glass],[keys[2]!,current.locale],['unrelated','keep']]);
    const setItem = vi.fn((key:string,value:string) => {
      if (key === failKey) throw new Error('restricted');
      items.set(key,value);
    });
    vi.stubGlobal('localStorage', {
      getItem: (key:string) => items.get(key) ?? null,
      setItem,
      removeItem: (key:string) => items.delete(key)
    });
    return {items,setItem};
  }
  afterEach(() => vi.unstubAllGlobals());

  it('compares current visible values, writes all three keys and preserves unrelated data', () => {
    const {items,setItem} = storage();
    expect(restoreBrowserPreferences(restored,current)).toBe(false);
    expect(setItem).not.toHaveBeenCalled();
    expect(restoreBrowserPreferences(current,restored)).toBe(true);
    expect(keys.map(key => items.get(key))).toEqual(['light','off','vi']);
    expect(items.get('unrelated')).toBe('keep');
  });

  it('never reports a failed persistence as successful; rolls back earlier writes when possible', () => {
    const {items} = storage('mh-glass');
    expect(() => restoreBrowserPreferences(current,restored)).toThrow('restricted');
    expect(keys.map(key => items.get(key))).toEqual(['dark','on','en']);
    expect(items.get('unrelated')).toBe('keep');
  });
});
