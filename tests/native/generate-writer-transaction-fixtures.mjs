import './register-typescript.mjs';
import { join } from 'node:path';
import { writeFile } from 'node:fs/promises';
import { createHash } from 'node:crypto';

const { buildSyntheticFm2013Save, SYNTHETIC_TEST_HMAC_KEY } =
  await import('../../packages/domain/src/fm2013-offline/synthetic.ts');
const { writePatchedFm2013Save } = await import('../../packages/domain/src/fm2013-offline/writer.ts');
const { EMPTY_SAVE_DRAFT_OVERLAY } = await import('../../packages/domain/src/fm2013-offline/editor-transactions.ts');

const root = process.argv[2];
if (!root) throw new Error('Expected a fresh fixture directory');
for (const compressed of [false, true]) {
  const prefix = compressed ? 'compressed' : 'plain';
  const source = await buildSyntheticFm2013Save({ compressed, gameVersion: '13.3.3f359652' });
  const digest = createHash('sha256').update(source).digest('hex');
  const options = { signingKey: SYNTHETIC_TEST_HMAC_KEY, expectedOriginalSha256: digest };
  const result = await writePatchedFm2013Save(source, {
    ...EMPTY_SAVE_DRAFT_OVERLAY, players: { 10011: { attributes: { finishing: 20 } } }
  }, options);
  const unrelated = await writePatchedFm2013Save(source, {
    ...EMPTY_SAVE_DRAFT_OVERLAY, players: { 10011: { attributes: { finishing: 20, passing: 20 } } }
  }, options);
  if (result.patchedFieldCount !== 1 || unrelated.patchedFieldCount !== 2 ||
      createHash('sha256').update(source).digest('hex') !== digest) {
    throw new Error('Fixture writer did not produce the exact synthetic diff');
  }
  for (const [name, bytes] of [['source', source], ['candidate', result.bytes], ['unrelated', unrelated.bytes]]) {
    await writeFile(join(root, `${prefix}-${name}.fm`), bytes, { flag: 'wx' });
  }
}
await writeFile(join(root, 'synthetic-key.bin'), SYNTHETIC_TEST_HMAC_KEY, { flag: 'wx' });

// Reparse must independently reject missing/wrong build and a different HMAC key.
for (const [name, spec] of [
  ['summaryless', { omitSummary: true }],
  ['wrong-build', { gameVersion: '13.3.3' }]
]) {
  const bytes = await buildSyntheticFm2013Save({ compressed: false, gameVersion: '13.3.3f359652', ...spec });
  await writeFile(join(root, `${name}.fm`), bytes, { flag: 'wx' });
}
const wrongKey = Uint8Array.from(SYNTHETIC_TEST_HMAC_KEY, byte => byte ^ 1);
const wrongKeySource = await buildSyntheticFm2013Save({
  compressed: false, gameVersion: '13.3.3f359652', signingKey: wrongKey
});
const wrongKeyCandidate = await writePatchedFm2013Save(wrongKeySource, {
  ...EMPTY_SAVE_DRAFT_OVERLAY, players: { 10011: { attributes: { finishing: 20 } } }
}, {
  signingKey: wrongKey, expectedOriginalSha256: createHash('sha256').update(wrongKeySource).digest('hex')
});
await writeFile(join(root, 'wrong-key-source.fm'), wrongKeySource, { flag: 'wx' });
await writeFile(join(root, 'wrong-key-candidate.fm'), wrongKeyCandidate.bytes, { flag: 'wx' });
