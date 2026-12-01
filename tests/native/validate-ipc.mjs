import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import './register-typescript.mjs';
const { parseNativePage, parseNativeSelection } = await import('../../apps/web/src/features/native-desktop/native-contract.ts');

const value = JSON.parse(await readFile(process.argv[2], 'utf8'));
const selection = parseNativeSelection(value.selection);
if (!selection || selection.source.writeCapability !== false) throw new Error('Native selection contract failed.');
const page = parseNativePage(value.page, selection.id, 'player', 0, 3);
if (page.total !== selection.source.database.counts.players) throw new Error('Native identity page count mismatch.');

const { parseNativeEntity } = await import('../../apps/web/src/features/native-desktop/native-entity-contract.ts');
if (new Set(value.details.map(detail => detail.kind)).size !== 7) throw new Error('Missing entity kinds.');
for (const detail of value.details) {
  const { kind } = detail;
  const uid = detail.record.identity.uid;
  parseNativeEntity(detail, selection.id, kind, uid, selection.context.mode);
  for (const rejected of [
    { ...detail, id: '99999' },
    { ...detail, mode: selection.context.mode === 'editor' ? 'realism' : 'editor' },
    { ...detail, record: { ...detail.record, private: null } },
    { ...detail, record: { ...detail.record, actualCa: 100 } },
    { ...detail, record: { ...detail.record, identity: { ...detail.record.identity, uid: uid + 1 } } }
  ]) {
    let accepted = false;
    try { parseNativeEntity(rejected, selection.id, kind, uid, selection.context.mode); accepted = true; } catch {}
    if (accepted) throw new Error('Native entity contract accepted a stale or widened response.');
  }
}

const { parseNativePersonPage } = await import('../../apps/web/src/features/native-desktop/native-person-contract.ts');
if (value.people.length !== 2) throw new Error('Missing native roster projections.');
for (const roster of value.people) {
  parseNativePersonPage(roster, selection.id, roster.kind, 0, 3, roster.query);
  if (roster.records.length) {
    const first = roster.records[0];
    for (const row of [{ ...first, private: null }, { ...first, actualCa: 190 }, { ...first, personKind: roster.kind === 'player' ? 'staff' : 'player' }]) {
      let accepted = false;
      try { parseNativePersonPage({ ...roster, records: [row, ...roster.records.slice(1)] }, selection.id, roster.kind, 0, 3, roster.query); accepted = true; } catch {}
      if (accepted) throw new Error('Native roster accepted a widened or invalid projection.');
    }
  }
}

const { parseNativeRoleFits } = await import('../../apps/web/src/features/native-desktop/native-role-contract.ts');
const { analyzeRoles, scoreRole } = await import('../../packages/domain/src/player-analysis.ts');
const { getRoleDutyProfile } = await import('../../packages/domain/src/football-role-registry.ts');
const player = value.details.find(detail => detail.kind === 'player').record;
for (const response of value.roleFits) {
  const actual = parseNativeRoleFits(response, selection.id, player.identity.uid, response.target);
  const target = response.target;
  const expected = target ? [scoreRole(player, getRoleDutyProfile('FM2013', target.roleId, target.position, target.duty))] : analyzeRoles(player);
  assert.deepEqual(actual, expected, 'Native public role fit differs from TypeScript oracle.');
  const invalid = { ...response, roles: [{ ...response.roles[0], actualCa: 180 }, ...response.roles.slice(1)] };
  let accepted = false;
  try { parseNativeRoleFits(invalid, selection.id, player.identity.uid, response.target); accepted = true; } catch {}
  if (accepted) throw new Error('Native role contract accepted a widened projection.');
}

const { parseDraftFields, parseBatchPreview } = await import('../../apps/web/src/features/native-desktop/native-draft-contract.ts');
assert.equal(value.draftFields.length, selection.context.mode === 'editor' ? 4 : 0);
for (const fields of value.draftFields) {
  assert.deepEqual(parseDraftFields(fields, selection.id, fields.kind, fields.uid), fields);
  const detail = value.details.find(detail => detail.kind === fields.kind).record;
  const { default: registry } = await import('../../packages/domain/src/fm2013-draft-fields.json', { with: { type: 'json' } });
  const expected = Object.entries(registry[fields.kind]).filter(([, spec]) => !spec.alias).flatMap(([field, spec]) => {
    const original = spec.path.split('.').reduce((value, path) => value?.[path], detail);
    if (original == null || (['potentialAbility', 'staffPa'].includes(field) && original < 1)) return [];
    return [{ kind: fields.kind, uid: fields.uid, field, original, value: original }];
  }).sort((a, b) => a.field < b.field ? -1 : a.field > b.field ? 1 : 0);
  assert.deepEqual(fields.fields, expected, 'Native field projection differs from source detail oracle.');
}

assert.equal(value.batchPreviews.length, selection.context.mode === 'editor' ? 4 : 0);
for (const { request, response } of value.batchPreviews) {
  assert.deepEqual(parseBatchPreview(response, selection.id, request), response);
  assert.throws(() => parseBatchPreview({ ...response, counts: { ...response.counts, matched: response.counts.matched + 1 } }, selection.id, request));
}

const { parseNativeAbilityBudget } = await import('../../apps/web/src/features/native-desktop/native-ability-contract.ts');
const { abilitySnapshot } = await import('./ability-oracle.mjs');
if (selection.context.mode === 'editor') {
  const response = parseNativeAbilityBudget(value.ability, selection.id, player.identity.uid, null);
  const expected = abilitySnapshot({ ...player, ...player.private }, selection.source.summary?.gameVersion?.trim() || null);
  assert.deepEqual(response.source, expected);
  assert.throws(() => parseNativeAbilityBudget({ ...response, source: { ...response.source, autoMatchAvailable: true } }, selection.id, player.identity.uid, null));
  const { token, ca, response: payload } = value.abilityPreview;
  const preview = parseNativeAbilityBudget(payload, selection.id, player.identity.uid, token);
  assert.deepEqual(preview.source, expected);
  assert.deepEqual(preview.proposed, abilitySnapshot({ ...player, ...player.private, actualCa: ca }, selection.source.summary?.gameVersion?.trim() || null));
} else {
  assert.equal(value.ability, null);
  assert.equal(value.abilityPreview, null);
}


const { parseDevelopmentSource, parseDevelopment } = await import('../../apps/web/src/features/native-desktop/native-development-contract.ts');
const {developmentResult,developmentAllocation} = await import('./development-oracle.mjs');
const developmentSource = parseDevelopmentSource(value.developmentSource,selection.id,player.identity.uid,selection.context.mode);
assert.equal(developmentSource.sourceId,selection.source.sha256);
if (!selection.draftPending || selection.context.mode === 'realism') {
  assert.deepEqual(developmentSource.attributes,player.attributes);
  assert.deepEqual(developmentSource.positions,player.positions);
}

const devPlayer={...developmentSource,actualCa:developmentSource.ability?.ca,potentialAbility:developmentSource.ability?.pa};
const pair={A:value.developmentPair[0],B:value.developmentPair[1]};
const dev = parseDevelopment(value.development,developmentSource,pair,value.developmentRequest);
assert.deepEqual(value.development.results[0],developmentResult(devPlayer,developmentSource.build,pair.A,selection.context.mode));
assert.deepEqual(dev.allocation,developmentAllocation(devPlayer,developmentSource.build,pair.A,value.developmentRequest.points));
assert.throws(()=>parseDevelopment({...value.development,writeCapability:true},developmentSource,pair,value.developmentRequest));
if(selection.context.mode==='realism') {
  assert.throws(()=>parseDevelopmentSource({...value.developmentSource,ability:{}},selection.id,player.identity.uid,'realism'));
  assert.throws(()=>parseDevelopment({...value.development,results:[{...value.development.results[0],editor:{}},value.development.results[1]]},developmentSource,pair,value.developmentRequest));
}

const { parseNativeSquad, parseNativeSquadCandidates } = await import('../../apps/web/src/features/native-desktop/native-squad-contract.ts');
const squad = parseNativeSquad(value.squad,selection,value.squadPlans);
const { compareSquadScenarios } = await import('../../packages/domain/src/squad-scenarios.ts');
assert.deepEqual(squad.comparison,compareSquadScenarios(squad.solutions.A,squad.solutions.B));
assert.equal(squad.total,selection.context.managedClub?.playerCount ?? selection.source.database.counts.players);
assert.throws(()=>parseNativeSquad({...value.squad,id:'99999'},selection,value.squadPlans));
assert.throws(()=>parseNativeSquad({...value.squad,solutions:[{...value.squad.solutions[0],actualCa:100},value.squad.solutions[1]]},selection,value.squadPlans));
const candidates = parseNativeSquadCandidates(value.squadCandidates,selection,'4-3-3','gk','');
assert.equal(candidates.records.length,Math.min(60,candidates.total));
assert.throws(()=>parseNativeSquadCandidates({...value.squadCandidates,mode:selection.context.mode==='realism'?'editor':'realism'},selection,'4-3-3','gk',''));

const {parseNativeTactical} = await import('../../apps/web/src/features/native-desktop/native-tactical-contract.ts');
const {nativeTacticalOracle} = await import('./tactical-oracle.mjs');
const {diagnoseTacticalScenario} = await import('../../packages/domain/src/tactical-diagnostics.ts');
const {analyzeRoleInteractions} = await import('../../packages/domain/src/role-interactions.ts');
const {previewTacticalAlternatives} = await import('../../packages/domain/src/tactical-advisor.ts');
const tactical = parseNativeTactical(value.tactical,selection,value.tacticalScenario,squad.solutions.A);
assert.deepEqual(value.tactical.report,nativeTacticalOracle(value.tacticalScenario,squad.solutions.A));
assert.deepEqual(tactical.shape,diagnoseTacticalScenario(value.tacticalScenario,squad.solutions.A));
assert.deepEqual(tactical.roles,{...analyzeRoleInteractions(value.tacticalScenario,squad.solutions.A),source:'native-save-and-manager-scenario'});
assert.deepEqual(tactical.advisor,previewTacticalAlternatives(value.tacticalScenario,squad.solutions.A));
assert.throws(()=>parseNativeTactical({...value.tactical,id:'99999'},selection,value.tacticalScenario,squad.solutions.A));
assert.throws(()=>parseNativeTactical({...value.tactical,report:{...value.tactical.report,actualCa:123}},selection,value.tacticalScenario,squad.solutions.A));

const {parseNativeSetPiece} = await import('../../apps/web/src/features/native-desktop/native-set-piece-contract.ts');
const setPiece=parseNativeSetPiece(value.setPiece,selection,squad.solutions.A,'corner-attack',{});
assert.equal(setPiece===null,!squad.solutions.A.complete);
assert.throws(()=>parseNativeSetPiece({...value.setPiece,id:'99999'},selection,squad.solutions.A,'corner-attack',{}));
assert.throws(()=>parseNativeSetPiece({...value.setPiece,routine:'corner-defend'},selection,squad.solutions.A,'corner-attack',{}));
assert.throws(()=>parseNativeSetPiece({...value.setPiece,actualCa:123},selection,squad.solutions.A,'corner-attack',{}));
if(setPiece){
  const plan=structuredClone(value.setPiece.plan);
  const row=plan.roles.find(r=>r.candidates.length>0);
  if(row){
    row.candidates[0].evidence[0].weight=99;
    assert.throws(()=>parseNativeSetPiece({...value.setPiece,plan},selection,squad.solutions.A,'corner-attack',{}));
  }
}
