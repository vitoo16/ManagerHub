import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';

const cases = JSON.parse(await readFile(process.argv[2], 'utf8'));
const normalize = value => JSON.parse(JSON.stringify(value, (key, v) =>
  key === 'coverage' && typeof v === 'number' ? Math.round(v * 1e12) / 1e12 : v));
let complete = 0;
for (const {request, response, expected, selection} of cases) {
  assert.equal(response.id, selection.id);
  assert.equal(response.mode, 'realism');
  assert.equal(response.clubUid, selection.context.managedClub.uid);
  assert.deepEqual(response.request, request);
  assert.deepEqual(normalize(response.data), normalize(expected), JSON.stringify(request));
  if (response.data.lanes) {
    complete++;
    assert.equal(response.data.own.lineup.length, 11);
    assert.equal(response.data.opposition.solution.lineup.length, 11);
    assert.equal(new Set([...response.data.own.lineup, ...response.data.opposition.solution.lineup].map(a=>a.playerId)).size, 22);
    assert.equal(response.data.lanes.length, 7);
  }
}
assert.equal(cases.length, 48);
assert(complete > 0 && complete < cases.length);
assert.equal(new Set(cases.filter(c=>c.response.data.lanes).map(c=>c.request.plan.formation+'/'+c.request.formation)).size,4);
console.log(`${cases.length} decoded opponent matchup reports match independently computed TypeScript lineup and lane evidence (${complete} complete, ${cases.length-complete} incomplete).`);
