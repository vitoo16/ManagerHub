import './register-typescript.mjs';
import { readFile } from 'node:fs/promises';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
const { bindDevelopmentSource, decodeDevelopmentLibrary, restoreDevelopmentRecord, previewDevelopmentRebase } =
  await import('../../packages/domain/src/development-scenario-library.ts');
const { uid, age, source, current, changedSource, changed, both } = JSON.parse(await readFile(process.argv[2], 'utf8'));
const player = input => ({
  id: input.sourceId.slice(0,12)+':'+uid, source:'decoded_save', nativeId:uid,
  age, attributes:input.attributes, positions:input.positions, leftFoot:input.leftFoot, rightFoot:input.rightFoot
});
const binding = await bindDevelopmentSource(player(source),source.sourceId,'FM2013',source.build);
const changedBinding = await bindDevelopmentSource(player(changedSource),changedSource.sourceId,'FM2013',changedSource.build);
for(const [snapshot,expected] of [[current,binding],[changed,changedBinding],[both,changedBinding]]) {
  assert.equal(snapshot.scope,expected.scope);
  assert.equal(snapshot.revision,expected.revision);
  assert.equal(snapshot.token,createHash('sha256').update(snapshot.raw).digest('hex'));
}
const original = decodeDevelopmentLibrary(current.raw,binding);
assert.deepEqual(restoreDevelopmentRecord(original.records[0],binding,player(source)),original.records[0].scenario);
const stale = decodeDevelopmentLibrary(changed.raw,changedBinding);
assert.throws(()=>restoreDevelopmentRecord(stale.records[0],changedBinding,player(changedSource)),/stale_development_scenario/);
const rebased = decodeDevelopmentLibrary(both.raw,changedBinding);
assert.deepEqual(rebased.records[1],original.records[0]);
assert.deepEqual(restoreDevelopmentRecord(rebased.records[0],changedBinding,player(changedSource)),
  previewDevelopmentRebase(stale,stale.records[0].id,changedBinding,player(changedSource)).scenario);
console.log('Actual Rust v1 bindings, CAS tokens, old and rebased assumptions agree with the TypeScript oracle');
