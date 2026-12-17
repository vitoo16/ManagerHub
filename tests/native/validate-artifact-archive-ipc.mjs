import './register-typescript.mjs';
import { readFile, writeFile } from 'node:fs/promises';
import assert from 'node:assert/strict';
import { join } from 'node:path';
const { nativeSaveScopeDigest, decodeSavedSquadPlans, restoreSavedSquadPlansForDigest } = await import('../../packages/domain/src/squad-plan-library.ts');
const { restoreSavedTacticalScenariosForDigest } = await import('../../packages/domain/src/tactical-scenarios.ts');
const { parseBoundScoutShortlist } = await import('../../packages/domain/src/scout-shortlist.ts');

const { selection, squad, tactical, scout, archives } = JSON.parse(await readFile(process.argv[2], 'utf8'));
const digest = await nativeSaveScopeDigest(selection.source.sha256, selection.context.managedClub?.uid ?? null);
const prefix = selection.source.sha256.slice(0, 12) + ':';
const parsed = restoreSavedSquadPlansForDigest(decodeSavedSquadPlans(squad), digest, {
  size: selection.source.database.counts.players, permits: id => id.startsWith(prefix)
});
assert.deepEqual(parsed, JSON.parse(squad));
assert.deepEqual(restoreSavedTacticalScenariosForDigest(tactical,digest,parsed.plans),JSON.parse(tactical));
assert.deepEqual(parseBoundScoutShortlist(scout,selection.source.sha256),JSON.parse(scout));
console.log('Three actual native user records accepted by existing exact-scope browser schemas');

const { createUserArtifactArchive, decodeUserArtifactArchive } = await import('../../packages/domain/src/user-artifact-archive.ts');
for (const [kind, raw] of Object.entries({squad_plans:squad, tactical_scenarios:tactical, scout_shortlist:scout})) {
  const native = await decodeUserArtifactArchive(archives[kind], kind);
  assert.equal(native.raw, raw);
  // Browser input is serialized in its own field order; it must not depend
  // on the ordering of the native writer.
  const browserRecord = Object.fromEntries(Object.entries(JSON.parse(raw)).reverse());
  await writeFile(join(process.argv[3], `browser-${kind}.json`),
    await createUserArtifactArchive(kind, JSON.stringify(browserRecord)));
}
console.log('Three native backups verified and Browser backups produced by the TypeScript codec');
