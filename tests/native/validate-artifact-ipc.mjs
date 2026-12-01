import './register-typescript.mjs';
import { readFile } from 'node:fs/promises';
import assert from 'node:assert/strict';
const { nativeSaveScopeDigest, decodeSavedSquadPlans, restoreSavedSquadPlansForDigest } = await import('../../packages/domain/src/squad-plan-library.ts');
const { restoreSavedTacticalScenariosForDigest } = await import('../../packages/domain/src/tactical-scenarios.ts');
const { parseBoundScoutShortlist } = await import('../../packages/domain/src/scout-shortlist.ts');

const { selection, squad, tactical, scout } = JSON.parse(await readFile(process.argv[2], 'utf8'));
const digest = await nativeSaveScopeDigest(selection.source.sha256, selection.context.managedClub?.uid ?? null);
const prefix = selection.source.sha256.slice(0, 12) + ':';
const parsed = restoreSavedSquadPlansForDigest(decodeSavedSquadPlans(squad), digest, {
  size: selection.source.database.counts.players, permits: id => id.startsWith(prefix)
});
assert.deepEqual(parsed, JSON.parse(squad));
assert.deepEqual(restoreSavedTacticalScenariosForDigest(tactical,digest,parsed.plans),JSON.parse(tactical));
assert.deepEqual(parseBoundScoutShortlist(scout,selection.source.sha256),JSON.parse(scout));
console.log('Three actual native user records accepted by existing exact-scope browser schemas');
