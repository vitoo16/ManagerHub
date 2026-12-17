import './register-typescript.mjs';
import { registerHooks } from 'node:module';
import { readFile, writeFile } from 'node:fs/promises';
import assert from 'node:assert/strict';

// Node's ESM loader does not resolve a directory index like the Web bundler.
registerHooks({resolve(specifier, context, next) {
  return next(specifier === './i18n' && context.parentURL?.endsWith('/preferences.ts')
    ? './i18n/index.ts' : specifier, context);
}});
const {createPreferenceArchive, readPreferenceArchive} = await import('../../apps/web/src/preference-archive.ts');
const raw = await readFile(process.argv[2], 'utf8');
const archive = await readPreferenceArchive(new File([raw], 'native.json'));
assert.deepEqual(archive.preferences, {schema:'managerhub.preferences.v1', theme:'dark', glass:'on', locale:'en'});
// Use a different valid member order to prove the digest binds the browser bytes.
const incoming = {locale:'vi', glass:'off', theme:'light', schema:'managerhub.preferences.v1'};
await writeFile(process.argv[3], await createPreferenceArchive(incoming));
console.log('Native appearance backup accepted by the Web codec; Browser backup generated.');
