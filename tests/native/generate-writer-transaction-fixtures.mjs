import './register-typescript.mjs';
import { join } from 'node:path';
import { writeFile } from 'node:fs/promises';
import { createHash, randomBytes } from 'node:crypto';
import { deflateSync } from 'node:zlib';

const { buildSyntheticFm2013Save, SYNTHETIC_TEST_HMAC_KEY } =
  await import('../../packages/domain/src/fm2013-offline/synthetic.ts');
const { writePatchedFm2013Save } = await import('../../packages/domain/src/fm2013-offline/writer.ts');
const { EMPTY_SAVE_DRAFT_OVERLAY } = await import('../../packages/domain/src/fm2013-offline/editor-transactions.ts');

const { parseFm2013Container, serializeRecursiveFmfDirectory, extractFm2013Member, encryptAfeMemberEnvelope } =
  await import('../../packages/domain/src/fm2013-offline/afe-container.ts');

// Relocate the DB away from the last physical extent, add opaque nested members and
// nonzero gaps, and retain directory order independently of physical member order.
async function withGapsAndNested(source, legacyBase) {
  const archive = await parseFm2013Container(source);
  const files = archive.directoryTree.files;
  const db = files.find(file => file.fullPath === 'game_db.dat');
  const humans = files.find(file => file.fullPath === 'humans.dat');
  const summary = files.find(file => file.fullPath === 'save_game_summary.dat');
  const extra = { ...humans, stem: 'opaque', filename: 'opaque.dat', fullPath: 'extra/opaque.dat' };
  const physical = legacyBase ? [db, extra, humans, summary] : [summary, db, extra, humans];
  const chunks = [];
  const entries = new Map();
  let offset = 0;
  for (const file of physical) {
    const gap = Buffer.from([0x11, offset & 255, 0xfe, 0x42]);
    chunks.push(gap);
    offset += gap.length;
    const original = file === extra ? humans : file;
    // Use stronger compression for the nested compressed DB to exercise growth as well
    // as the ordinary fixture's shrink path under the independent Rust compressor.
    const stored = archive.compressed && file === db
      ? await encryptAfeMemberEnvelope(deflateSync(await extractFm2013Member(source, archive, 'game_db.dat'), { level: 9 }))
      : source.subarray(18 + original.offset, 18 + original.offset + original.storedBytes);
    chunks.push(stored);
    entries.set(file.fullPath, { ...file, offset, storedBytes: stored.length });
    offset += stored.length;
  }
  const tail = Buffer.from([0xab, 0x0c, 0x97]);
  chunks.push(tail);
  offset += tail.length;
  const tree = {
    ...archive.directoryTree,
    files: files.map(file => entries.get(file.fullPath)),
    subDirs: [{ name: 'extra', rootHeader: 0, files: [entries.get(extra.fullPath)], subDirs: [] }]
  };
  const header = Buffer.from(source.subarray(0, 18));
  header.writeUInt32LE(18 + offset - (legacyBase ? 0 : 9), 9);
  header.writeUInt32LE(legacyBase ? 0 : 9, 13);
  return Buffer.concat([header, ...chunks, source.subarray(archive.directoryOffset, archive.directoryOffset + 9),
    deflateSync(serializeRecursiveFmfDirectory(tree))]);
}

const root = process.argv[2];
if (!root) throw new Error('Expected a fresh fixture directory');
for (const [prefix, compressed, nested] of [
  ['plain', false, false], ['compressed', true, false],
  ['plain-nested', false, true], ['compressed-nested', true, true]
]) {
  const base = await buildSyntheticFm2013Save({ compressed, gameVersion: '13.3.3f359652' });
  const source = nested ? await withGapsAndNested(base, !compressed) : base;
  await writeFile(join(root, `${prefix}-envelope.bin`), randomBytes(32), { flag: 'wx' });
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
  ['wrong-build', { gameVersion: '13.3.3' }],
  ['wrong-version', { gameDbVersion: 0x773 }]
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
