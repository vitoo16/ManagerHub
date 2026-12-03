import './register-typescript.mjs';
import { join } from 'node:path';
import { readFile } from 'node:fs/promises';
import assert from 'node:assert/strict';

const { parseFm2013Container, extractFm2013Member, verifyGameDbHmacSha512 } =
  await import('../../packages/domain/src/fm2013-offline/afe-container.ts');
const root = process.argv[2];
if (!root) throw new Error('Expected a private synthetic fixture directory');
const key = await readFile(join(root, 'synthetic-key.bin'));

for (const prefix of ['plain', 'compressed', 'plain-nested', 'compressed-nested']) {
  const [source, oracle, native] = await Promise.all(
    ['source', 'candidate', 'native'].map(name => readFile(join(root, `${prefix}-${name}.fm`)))
  );
  const [before, expected, after] = await Promise.all(
    [source, oracle, native].map(bytes => parseFm2013Container(bytes))
  );
  const oldDb = before.allMembers.find(file => file.fullPath === 'game_db.dat');
  const newDb = after.allMembers.find(file => file.fullPath === 'game_db.dat');
  const delta = newDb.storedBytes - oldDb.storedBytes;
  if (prefix === 'compressed-nested') assert(delta > 0, 'expected a growing nested extent');
  if (!before.compressed) assert.equal(delta, 0);
  assert.equal(after.compressed, before.compressed);
  assert.equal(after.directoryMetaLen, before.directoryMetaLen);
  assert.equal(after.directoryOffset, before.directoryOffset + delta);
  assert.deepEqual(native.subarray(0, 9), source.subarray(0, 9));
  assert.equal(native[17], source[17]);
  const start = 18 + oldDb.offset;
  assert.deepEqual(native.subarray(18, start), source.subarray(18, start));
  assert.deepEqual(native.subarray(start + newDb.storedBytes, after.directoryOffset),
    source.subarray(start + oldDb.storedBytes, before.directoryOffset));
  assert.notDeepEqual(native.subarray(start + 8, start + 40), source.subarray(start + 8, start + 40));
  function mapTree(node) {
    return {
      ...node,
      files: node.files.map(file => file.fullPath === 'game_db.dat'
        ? { ...file, storedBytes: newDb.storedBytes }
        : { ...file, offset: file.offset + (file.offset > oldDb.offset ? delta : 0) }),
      subDirs: node.subDirs.map(mapTree)
    };
  }
  assert.deepEqual(after.directoryTree, mapTree(before.directoryTree));
  const expectedDb = await extractFm2013Member(oracle, expected, 'game_db.dat');
  const nativeDb = await extractFm2013Member(native, after, 'game_db.dat');
  assert.deepEqual(nativeDb, expectedDb); // Full decoded DB including HMAC, not just the expected field.
  assert(await verifyGameDbHmacSha512(nativeDb, key));
  console.log(`${prefix}: independent TypeScript raw DB/HMAC, directory, envelopes and gaps agree; native extent delta=${delta}`);
}
