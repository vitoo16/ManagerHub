import { installNativeExportMock, nativeExport, type NativeExportWindow } from './helpers/native-export';
import { expect, test } from '@playwright/test';
import { createHash } from 'node:crypto';
import { bindDevelopmentSource, emptyDevelopmentLibrary, type DevelopmentLibrary } from '../../packages/domain/src/development-scenario-library';
import { ATTRIBUTE_LABELS, type PlayerExport } from '../../packages/domain/src/player-import';
import { analyzeRoles, scoreRole, ROLE_PROFILES } from '../../packages/domain/src/player-analysis';
import { getRoleDutyProfile } from '../../packages/domain/src/football-role-registry';
import { abilitySnapshot } from '../native/ability-oracle.mjs';
import { developmentResult, developmentAllocation } from '../native/development-oracle.mjs';
import { assessSquadContribution } from '../../packages/domain/src/recruitment-preview';
import { assessScoutClubScenario } from '../../packages/domain/src/scout-club-scenario';
import { compareScoutCandidatesForSlot } from '../../packages/domain/src/scout-slot-need';
import type { ScoutRequest } from '../../apps/web/src/features/native-desktop/native-scout-contract';
import AxeBuilder from '@axe-core/playwright';
import { HIDDEN_KEYS, POSITION_KEYS } from '../../apps/web/src/features/player-attribute-fields';
import { buildSyntheticFm2013Save } from '../../packages/domain/src/fm2013-offline/synthetic';

test('native shell shares mode and managed club, disposes private records and excludes browser sources', async ({ page }, testInfo) => {
  test.setTimeout(90_000);
  // This tests renderer lifecycle against the typed IPC contract, not the Windows host.
  // Actual Rust-produced projections and stale-token rejection are covered by differential.rs.
  const attributes = Object.fromEntries(Object.keys(ATTRIBUTE_LABELS).map(key => [key, 10]));
  const positions = Object.fromEntries(POSITION_KEYS.map(key => [key, key === 'ST' ? 20 : 1]));
  const ranking = analyzeRoles({ attributes } as Parameters<typeof analyzeRoles>[0]);
  const target = { roleId: 'central-midfielder', position: 'MC', duty: 'support' } as const;
  const dutyScore = scoreRole({ attributes }, getRoleDutyProfile('FM2013', target.roleId, target.position, target.duty)!);
  const playerInput = { attributes, positions, leftFoot: 10, rightFoot: 10, actualCa: 130, potentialAbility: 160 };
  const sourceBudget = abilitySnapshot(playerInput, '13.3.3f359652');
  const proposedBudget = abilitySnapshot({ ...playerInput, actualCa: 180 }, '13.3.3f359652');
  const hiddenPlaying = Object.fromEntries(HIDDEN_KEYS.map(field => [field.key, 10]));
  await page.exposeFunction('__mhDevelopmentOracle', (input, scenarios, request, mode) => ({
    results: scenarios.map(scenario => developmentResult(input, '13.3.3f359652', scenario, mode)),
    allocation: request ? developmentAllocation(input, '13.3.3f359652', request.scenario, request.points) : null
  }));
  const scoutPlayer={id:'a'.repeat(12)+':1001',name:'Native Player',position:'ST (C)',club:'Native Club',clubUid:9001,age:24};
  const scoutRoster=[{...scoutPlayer,attributes}] as PlayerExport[];
  const developmentBinding=await bindDevelopmentSource({
    id:scoutPlayer.id,source:'decoded_save',nativeId:1001,age:24,attributes,positions,leftFoot:10,rightFoot:10
  },'a'.repeat(64),'FM2013','13.3.3f359652');
  const oldLibrary:DevelopmentLibrary={...emptyDevelopmentLibrary(developmentBinding),records:[{
    id:'legacy-1',name:'Old development plan',savedAt:'2026-12-01T12:34:56.789Z',revision:'b'.repeat(64),
    scenario:{target,benchmark:16,overrides:{passing:8},locked:[]}
  }]};
  const legacyRaw=JSON.stringify(oldLibrary);
  const legacyKey='mh.development.v1:'+developmentBinding.scope;
  let storedDevelopment:string|null=null;
  const token=()=>storedDevelopment===null?null:createHash('sha256').update(storedDevelopment).digest('hex');
  await page.exposeFunction('__mhDevelopmentStore',(command:string,args:{uid:number;revision?:string;expected?:string|null;raw?:string})=>{
    expect(args.uid).toBe(1001);
    if(command==='write_native_development_library'){
      expect(args.revision).toBe(developmentBinding.revision);
      expect(args.expected).toBe(token());
      storedDevelopment=args.raw!;
      expect(JSON.parse(storedDevelopment).scope).toBe(developmentBinding.scope);
    }
    return {...developmentBinding,raw:storedDevelopment,token:token()};
  });
  let storedShortlist:string|null=null;
  await page.exposeFunction('__mhShortlistStore',(command:string,args:{kind:string;raw?:string;importOnly?:boolean})=>{
    expect(args.kind).toBe('scout_shortlist');
    if(command==='read_native_artifact')return storedShortlist;
    if(command==='forget_native_artifact'){storedShortlist=null;return;}
    if(args.importOnly&&storedShortlist!==null)throw new Error('storage_conflict');
    expect(JSON.parse(args.raw!).playerIds).toEqual([scoutPlayer.id]);
    storedShortlist=args.raw!;
  });
  await page.exposeFunction('__mhScoutOracle',(request:ScoutRequest)=>{
    if(request.kind==='shortlist')return {rows:request.ids.map(()=>({player:scoutPlayer,bestRole:{id:ranking[0]!.id,score:ranking[0]!.score,coverage:ranking[0]!.coverage}}))};
    if(request.kind==='roles'){const result=scoreRole(scoutRoster[0]!,ROLE_PROFILES.find(role=>role.id===request.roleId)!);return {rows:request.ids.map(()=>({player:scoutPlayer,result})),reference:request.referenceId?{player:scoutPlayer,result}:null};}
    if(request.kind==='contribution')return assessSquadContribution(scoutRoster,request.playerId,request.formation);
    return {scenario:request.candidateId?assessScoutClubScenario(scoutRoster,'Native Club',request.candidateId,request.formation):null,
      slotNeed:compareScoutCandidatesForSlot(scoutRoster,'Native Club',request.formation,request.slotId,request.ids,request.candidateId??undefined)};
  });
  await installNativeExportMock(page);
  await page.addInitScript(({ attributes, positions, ranking, dutyScore, sourceBudget, proposedBudget, hiddenPlaying }) => {
    const club = { uid: 9001, rowId: 0, name: 'Native Club', clubUid: null };
    const player = { uid: 1001, rowId: 1, name: 'Native Player', clubUid: club.uid };
    const staff = { uid: 1002, rowId: 2, name: 'Native Staff', clubUid: club.uid };
    const source = {
      path: 'C:/career.fm', fileName: 'career.fm', size: 100, sha256: 'a'.repeat(64),
      compressed: true, memberCount: 3, summary: { databaseLabel: 'Synthetic', gameVersion: '13.3.3f359652', gameDate: null }, managedHumans: [], languageDb: null, writeCapability: false,
      database: { gameDbVersion: 0x774, headerGameDate: null, checksumVerified: false,
        counts: { players: 1, staff: 1, humans: 0, clubs: 1, teams: 0, stadiums: 0, nations: 0,
          competitions: 0, cities: 0, awards: 0, injuries: 0, derbies: 0, currencies: 0, languages: 0, totalPersons: 2 } }
    };
    type Context = { mode: 'realism' | 'editor'; managedClub: { uid: number; name: string; playerCount: number } | null };
    type DraftStatus = { changedFields: number; undoCount: number; redoCount: number; historyTruncated: boolean };
    type Selection = { id: string; sessionId: string; context: Context; source: typeof source; draftPending: boolean; draft: DraftStatus | null };
    type EditKind = 'staff' | 'player';
    const original = { staff: 123, player: 130 };
    const draftValues = { ...original };
    let editKind: EditKind = 'staff';
    const fieldFor = (kind: EditKind) => ({ kind, uid: kind === 'staff' ? staff.uid : player.uid,
      field: kind === 'staff' ? 'staffCa' : 'actualCa', original: original[kind] });
    let undo = false;
    let redo = false;
    let proposed = 123;
    let token = 0;
    const draftStatus = () => ({ changedFields: Number(draftValues.staff !== original.staff) + Number(draftValues.player !== original.player), undoCount: Number(undo), redoCount: Number(redo), historyTruncated: false });
    let selected: Selection | null = null;
    let revision = 0;
    let picks = 0;
    let recoveryReads = 0;
    let recoveryRefreshed = false;
    const cacheProbe = { expected: '', action: 'cancel', requests: [] as string[], recordReads: 0 };
    Object.assign(window, {__mhCacheProbe: cacheProbe});
    Object.defineProperty(window, 'isTauri', { value: true });
    Object.defineProperty(window, '__TAURI_EVENT_PLUGIN_INTERNALS__', { value: { unregisterListener: () => undefined } });
    Object.defineProperty(window, '__TAURI_INTERNALS__', { value: {
      transformCallback: () => 1,
      invoke: async (command: string, args: Record<string, unknown> = {},options?:unknown) => {
        if(command.endsWith('_native_export'))return (window as unknown as NativeExportWindow).__mhNativeExport(command,args,options);
        if (command === 'plugin:event|listen') return 1;
        if (command === 'plugin:event|unlisten' || command === 'cancel_selection') return;
        if (command === 'read_native_preferences') return {schema:'managerhub.preferences.v1',theme:'dark',glass:'on',locale:'en'};
        if (command === 'write_native_preferences') return args.value;
        if (command === 'read_native_player_library') return {token:'0'.repeat(64),items:[],pending:[]};
        if (command === 'read_native_inspections') return {token:'0'.repeat(64),records:[]};
        if (command === 'native_recovery_status') {
          if (Object.keys(args).length) throw 'invalid_query';
          return recoveryRefreshed ? {state:'attention_required',entries:2}
            : ++recoveryReads === 1 ? {state:'scanning'} : {state:'not_initialized'};
        }
        if (command === 'refresh_native_recovery') {
          if (Object.keys(args).length) throw 'invalid_query';
          recoveryRefreshed = true;
          return {state:'scanning'};
        }
        if (command === 'selected_save') return selected;
        if (command === 'pick_save') {
          if (args.expectedSha256 !== undefined) {
            cacheProbe.requests.push(String(args.expectedSha256));
            if (args.expectedSha256 !== cacheProbe.expected) throw 'invalid_query';
            if (cacheProbe.action === 'cancel') return null;
            if (cacheProbe.action === 'mismatch') throw 'source_mismatch';
            const id = String(++revision);
            selected = {id, sessionId:id, source:{...source, sha256:cacheProbe.expected, fileName:'recovered.fm',path:'C:/recovered.fm'}, draftPending:false,draft:null,context:{mode:'realism',managedClub:null}};
            return selected;
          }
          const id = String(++revision);
          selected = { id, sessionId: id, source, draftPending: false, draft: null, context: { mode: 'realism', managedClub: null } };
          // Simulate the native publication succeeding but its second response being malformed.
          return ++picks === 2 ? { ...selected, unexpected: true } : selected;
        }
        if (!selected || selected.id !== args.id) throw 'stale_selection';
        if (command === 'close_selected') { selected = null; return; }
        if (command === 'set_native_context') {
          const mode = args.mode;
          if ((mode !== 'editor' && mode !== 'realism') || (args.managedClubUid !== null && args.managedClubUid !== club.uid)) throw 'invalid_query';
          selected = { ...selected, id: String(++revision), draft: mode === 'editor' ? draftStatus() : null, context: { mode, managedClub: args.managedClubUid === null ? null : { uid: club.uid, name: club.name, playerCount: 1 } } };
          return selected;
        }
        if (command.endsWith('_native_development_library')) return (window as unknown as {__mhDevelopmentStore:(command:string,args:object)=>Promise<unknown>}).__mhDevelopmentStore(command,args);
        if (command.endsWith('_native_artifact')) return (window as unknown as {__mhShortlistStore:(command:string,args:object)=>Promise<unknown>}).__mhShortlistStore(command,args);
        if (command === 'query_native_scout') {
          const oracle=(window as unknown as {__mhScoutOracle:(request:unknown)=>Promise<unknown>}).__mhScoutOracle;
          return {id:selected.id,mode:selected.context.mode,request:args.request,data:await oracle(args.request)};
        }
        if (command === 'query_native_development_source' || command === 'query_native_development') {
          if (args.uid !== player.uid) throw 'invalid_query';
          const mode = selected.context.mode;
          const common = {id:selected.id,uid:player.uid,mode};
          const input = {attributes,positions,leftFoot:10,rightFoot:10,
            ...(mode==='editor' ? {actualCa:draftValues.player,potentialAbility:160} : {})};
          if (command === 'query_native_development_source') return {...common,sourceId:source.sha256,build:source.summary.gameVersion,
            attributes,positions,leftFoot:10,rightFoot:10,
            ...(mode==='editor' ? {ability:draftValues.player===180?proposedBudget:sourceBudget,draftCa:draftValues.player!==130,draftPa:false} : {})};
          const oracle = (window as unknown as {__mhDevelopmentOracle:(input:unknown,scenarios:unknown,request:unknown,mode:unknown)=>Promise<object>}).__mhDevelopmentOracle;
          return {...common,...await oracle(input,args.scenarios,args.request,mode)};
        }
        if (command === 'query_native_ability_budget') {
          if (selected.context.mode !== 'editor' || args.uid !== player.uid) throw 'editor_required';
          if (args.previewToken !== null && args.previewToken !== String(token)) throw 'stale_preview';
          return { id: selected.id, uid: player.uid, previewToken: args.previewToken, source: sourceBudget,
            draft: draftValues.player === 180 ? proposedBudget : null,
            proposed: args.previewToken !== null && editKind === 'player' && proposed === 180 ? proposedBudget : null };
        }
        if (command === 'query_native_draft_fields' || command === 'query_native_draft_changes' || command === 'preview_native_draft' || command === 'preview_native_batch_draft' || command === 'apply_native_draft' || command === 'act_native_draft') {
          if (selected.context.mode !== 'editor') throw 'editor_required';
          if (command === 'query_native_draft_fields') {
            const kind = args.kind as EditKind;
            return { id: selected.id, kind, uid: args.uid, fields: [{ ...fieldFor(kind), value: draftValues[kind] }] };
          }
          if (command === 'query_native_draft_changes') {
            const changes = (['staff', 'player'] as const).filter(kind => draftValues[kind] !== original[kind]).map(kind => ({ ...fieldFor(kind), value: draftValues[kind] }));
            return { id: selected.id, offset: args.offset, total: changes.length, changes };
          }
          if (command === 'preview_native_draft') {
            const inputs = args.inputs as { kind: EditKind; value: number }[];
            editKind = inputs[0]!.kind; proposed = inputs[0]!.value;
            return { id: selected.id, token: String(++token), changes: [{ ...fieldFor(editKind), before: draftValues[editKind], after: proposed }] };
          }
          if (command === 'preview_native_batch_draft') {
            const request = args.request as { type: string; kind: string; scope: { all: boolean }; fields: { field: string; value: number }[] };
            if (request.type !== 'mass' || request.kind !== 'staff' || !request.scope.all || request.fields[0]?.field !== 'staffCa') throw 'invalid_query';
            editKind = 'staff'; proposed = request.fields[0].value;
            const changed = Number(proposed !== draftValues.staff);
            return { id: selected.id, counts: { matched: 1, changed, unavailable: 0, unchanged: 1 - changed },
              preview: changed ? { id: selected.id, token: String(++token), changes: [{ ...fieldFor('staff'), before: draftValues.staff, after: proposed }] } : null };
          }
          if (command === 'apply_native_draft') { if (args.token !== String(token)) throw 'stale_preview'; draftValues[editKind] = proposed; undo = true; redo = false; }
          if (command === 'act_native_draft') {
            if (args.action === 'undo') { draftValues[editKind] = original[editKind]; undo = false; redo = true; }
            if (args.action === 'redo') { draftValues[editKind] = proposed; undo = true; redo = false; }
            if (args.action === 'discard') { Object.assign(draftValues, original); undo = false; redo = false; }
          }
          selected = { ...selected, id: String(++revision), draftPending: undo || redo, draft: draftStatus() };
          return selected;
        }
        if (command === 'query_native_identities' || command === 'query_native_people') {
          const kindRows = args.kind === 'player' ? [player] : args.kind === 'staff' ? [staff] : args.kind === 'club' ? [club] : [];
          const query = args.query as { clubUid: number | null; search: string };
          const records = kindRows.filter(row => (query.clubUid === null || query.clubUid === row.clubUid) &&
            (!query.search || row.name.toLowerCase().includes(query.search.toLowerCase()) || String(row.uid) === query.search));
          return { id: selected.id, kind: args.kind, total: records.length, offset: args.offset, query: args.query,
            records: command === 'query_native_people' ? records.map(identity => ({
              identity, personKind: args.kind, calendarAge: 24, primaryNationUid: null, primaryNationName: null,
              clubName: club.name, weeklyWageGbp: 0, contractExpiresAt: '2015-06-30',
              ...(args.kind === 'player' ? { positionSummary: 'ST (C)', marketValueGbp: 0, isLoanedIn: false,
                parentClubUid: null, parentClubName: null, squadNumber: 9 } : { isHuman: false, jobType: 3 })
            })) : records };
        }
        if (command === 'query_native_role_fits') {
          if (args.uid !== player.uid || selected.context.mode !== 'realism') throw 'invalid_query';
          return { id: selected.id, uid: args.uid, target: args.target, roles: args.target === null ? ranking : [dutyScore] };
        }
        if (command === 'query_native_detail') {
          const mode = selected.context.mode;
          const record = args.kind === 'player' ? {
            identity: player, personTag: 2, firstName: 'Native', lastName: 'Player', commonName: null, fullName: player.name,
            primaryNationName: null, clubName: club.name, clubShortName: club.name, birthDate: null, calendarAge: 24, teamType: null,
            primaryNationUid: null, birthCityUid: null, birthCityName: null, teamUid: null, contract: null, positions, attributes,
            positionSummary: 'ST (C)', leftFoot: 10, rightFoot: 10, heightCm: 180, weightKg: 75, morale: 10,
            marketValueGbp: 0, intCaps: 0, intGoals: 0, isLoanedIn: false, parentClubUid: null, parentClubName: null,
            ...(mode === 'editor' ? { private: { actualCa: 130, potentialAbility: 160, homeReputation: 100, currentReputation: 200, worldReputation: 300, hiddenPlaying, personality: null } } : {})
          } : args.kind === 'staff' ? {
            identity: staff, personTag: 1, firstName: 'Native', lastName: 'Staff', commonName: null, primaryNationName: null, clubName: club.name, birthDate: null, calendarAge: null, teamType: null,
            primaryNationUid: null, birthCityUid: null, teamUid: null, contract: null, isHuman: false, attributes: null,
            ...(mode === 'editor' ? { private: { staffCa: 123, staffPa: -9, homeReputation: 100, currentReputation: 200, worldReputation: 300 } } : {})
          } : {
            identity: club, shortName: 'Native Club', sixLetterName: 'NATIVE', nickname: '',
            nationUid: null, nationName: null, cityUid: null, cityName: null, yearFounded: null,
            trainingFacilities: null, youthFacilities: null, youthCoaching: null, youthRecruitment: null,
            professionalStatus: 0, financeType: 'none', balanceGbp: null, transferBudgetGbp: null,
            transferBudgetSeasonGbp: null, weeklyWageBillGbp: null, weeklyWageBudgetGbp: null, primaryStadiumUid: null,
            primaryCompUid: null, firstTeamReputation: null, playerCount: 1, staffCount: 1
          };
          return { id: selected.id, kind: args.kind, mode, record };
        }
        throw new Error('Unexpected native command: ' + command);
      }
    } });
  }, { attributes, positions, ranking, dutyScore, sourceBudget, proposedBudget, hiddenPlaying });
  await page.goto('/#/saves');
  const panel = page.locator('.native-save-selection');
  const recovery = panel.getByRole('region', {name:'Native recovery inventory'});
  await expect(recovery.getByRole('status')).toHaveText('No native recovery inventory has been initialized.');
  await recovery.getByRole('button', {name:'Refresh recovery inventory'}).click();
  await expect(recovery.getByRole('status')).toHaveText('Unverified recovery entries: 2. Retain them for review.');
  await expect(recovery).toContainText('original-save writing and recovery remain disabled');
  await expect(recovery.getByRole('button')).toHaveCount(1);
  await panel.getByRole('button', { name: 'Open local .fm' }).click();
  await expect(panel).toContainText('career.fm');
  await expect(page.locator('.file-drop')).toHaveCount(0);
  await panel.getByLabel('Identity type').selectOption('staff');
  await panel.getByRole('button', { name: 'Native Staff' }).click();
  await expect(panel).toContainText('Public details only');
  await panel.getByText('Source names', { exact: true }).click();
  await expect(panel.getByText('First name', { exact: true })).toBeVisible();
  await expect(panel.getByText('Native', { exact: true })).toBeVisible();
  await expect(panel.getByText('Actual CA', { exact: true })).toHaveCount(0);
  await panel.getByRole('button', { name: 'Editor mode', exact: true }).click();
  await expect(panel.getByText('Source values; use the native draft editor to stage changes.')).toBeVisible();
  await panel.getByText('Ability & Reputation', { exact: true }).click();
  await expect(panel.getByText('123', { exact: true })).toBeVisible();
  await expect(panel.getByText('-9', { exact: true })).toBeVisible();
  await panel.getByText('Native mass edit & presets', { exact: true }).click();
  await panel.getByRole('tab', { name: 'Staff fields' }).click();
  await panel.getByLabel('Include all records of this type').check();
  await panel.getByRole('combobox', { name: 'Draft field', exact: true }).selectOption('staffCa');
  await panel.getByLabel('Proposed value', { exact: true }).fill('150');
  await panel.getByRole('button', { name: 'Preview mass edit' }).click();
  await expect(panel.getByText('1 matched · 1 changes · 0 unavailable · 0 unchanged')).toBeVisible();
  await panel.getByRole('button', { name: 'Apply native draft' }).click();
  await expect(panel.getByText('Native draft fields: 1')).toBeVisible();
  await panel.getByRole('button', { name: 'Discard native drafts' }).click();
  await panel.getByRole('button', { name: 'Confirm discard' }).click();
  await expect(panel.getByText('Native draft fields: 0')).toBeVisible();
  await panel.getByText('Native mass edit & presets', { exact: true }).click();
  await panel.getByText('Native draft editor', { exact: true }).click();
  await panel.getByLabel('Draft field', { exact: true }).selectOption('staffCa');
  await panel.getByLabel('Proposed value', { exact: true }).fill('145');
  await panel.getByRole('button', { name: 'Queue draft field' }).click();
  await panel.getByRole('button', { name: 'Preview changes', exact: true }).click();
  await expect(panel.getByRole('region', { name: 'Native draft preview' })).toContainText('145');
  await panel.getByRole('button', { name: 'Apply native draft' }).click();
  await expect(panel.getByText('Native draft fields: 1')).toBeVisible();
  await expect(panel.getByRole('button', { name: 'Close selected file' })).toBeDisabled();
  await panel.getByText('Review native draft changes').click();
  await expect(panel.getByRole('cell', { name: '145', exact: true })).toBeVisible();
  await panel.getByRole('button', { name: 'Undo', exact: true }).click();
  await expect(panel.getByText('Native draft fields: 0')).toBeVisible();
  await panel.getByRole('button', { name: 'Redo', exact: true }).click();
  await expect(panel.getByText('Native draft fields: 1')).toBeVisible();
  await panel.getByRole('button', { name: 'Realism mode', exact: true }).click();
  await expect(panel).toContainText('Public details only');
  await expect(panel.getByText('123', { exact: true })).toHaveCount(0);
  await expect(panel.getByText('145', { exact: true })).toHaveCount(0);
  await expect(panel.getByRole('region', { name: 'Native draft history' })).toHaveCount(0);
  await expect(panel.getByRole('button', { name: 'Open local .fm' })).toBeDisabled();
  await panel.getByRole('button', { name: 'Editor mode', exact: true }).click();
  await panel.getByRole('button', { name: 'Discard native drafts', exact: true }).click();
  await panel.getByRole('button', { name: 'Confirm discard' }).click();
  await expect(panel.getByRole('button', { name: 'Close selected file' })).toBeEnabled();
  await panel.getByRole('button', { name: 'Realism mode', exact: true }).click();

  await panel.getByLabel('Identity type').selectOption('club');
  await panel.getByRole('button', { name: 'Native Club', exact: true }).click();
  await panel.getByRole('button', { name: 'Browse club staff' }).click();
  await expect(panel.getByLabel('Filter by club UID')).toHaveValue('9001');
  await expect(panel.getByLabel('Identity type')).toHaveValue('staff');
  await expect(panel.getByRole('button', { name: 'Native Staff', exact: true })).toBeVisible();
  await panel.getByLabel('Identity type').selectOption('club');
  await panel.getByRole('button', { name: 'Native Club', exact: true }).click();
  await panel.getByRole('button', { name: 'Set native managed club' }).click();
  await expect(panel.getByText('Managed club: Native Club')).toBeVisible();
  await panel.getByRole('button', { name: 'Browse managed club players' }).click();
  await expect(panel.getByLabel('Identity type')).toHaveValue('player');
  await expect(panel.getByLabel('Filter by club UID')).toHaveValue('9001');
  await expect(panel.getByRole('button', { name: 'Native Player' })).toBeVisible();
  await panel.getByRole('button', { name: 'Reset native query' }).click();
  await expect(panel.getByLabel('Filter by club UID')).toHaveValue('');
  await expect(panel.getByText('Managed club: Native Club')).toBeVisible();
  await page.goto('/#/players');
  await expect(page.getByRole('heading', { name: 'Player Lab', exact: true })).toBeVisible();
  await expect(panel.getByRole('button', { name: 'Native Player' })).toBeVisible();
  await expect(panel.getByRole('cell', { name: 'ST (C)', exact: true })).toBeVisible();
  await expect(panel.getByRole('cell', { name: '2015-06-30', exact: true })).toBeVisible();
  await expect(panel.getByLabel('Identity type')).toHaveCount(0);
  await expect(panel.getByText('Managed club: Native Club')).toBeVisible();
  await expect(panel).toContainText('career.fm');
  await panel.getByRole('button', { name: 'Native Player', exact: true }).click();
  await panel.getByText('Role fit', { exact: true }).click();
  await expect(panel.getByRole('button', { name: /Advanced Forward.*47\/100/ })).toBeVisible();
  await panel.getByRole('button', { name: /Advanced Forward.*47\/100/ }).click();
  await expect(panel.getByText('Inputs used for this role')).toBeVisible();
  await panel.getByLabel('Explore FM2013 role and duty reference').check();
  await expect(panel.getByLabel('Target role')).toHaveValue('central-midfielder');
  await expect(panel.locator('.insight-line').filter({ hasText: 'Role fit' })).toContainText('47/100');
  await expect(panel.getByText('Inputs used for this role')).toBeVisible();
  await panel.getByLabel('Target duty').selectOption('automatic');
  await expect(panel).toContainText('Automatic duty depends on the tactical strategy.');
  await expect(panel.getByText('Inputs used for this role')).toHaveCount(0);
  await panel.getByRole('button',{name:'Recruitment assessment',exact:true}).click();
  await expect(panel.getByText('A complete starting eleven cannot be built from this list yet.')).toBeVisible();
  await panel.getByLabel('Recruitment roster scope').selectOption('all');
  await expect(panel.getByText('A complete starting eleven cannot be built from this list yet.')).toBeVisible();
  await panel.getByRole('button',{name:'Add selected player to shortlist',exact:true}).click();
  await panel.getByRole('tab',{name:'Scouting shortlist (1)',exact:true}).click();
  const shortlist=panel.getByRole('region',{name:'Scouting shortlist'});
  await expect(shortlist.locator('.scout-shortlist__candidates li')).toHaveCount(1);
  await shortlist.getByRole('button',{name:'Save shortlist locally'}).click();
  await expect(shortlist).toContainText('Shortlist saved on this device for this exact save.');
  const stored=JSON.parse(storedShortlist!);
  expect(await page.evaluate(()=>localStorage.getItem('mh.scout-shortlist-native.v1:'+'a'.repeat(64)))).toBeNull();
  expect(stored.playerIds).toEqual([scoutPlayer.id]); expect(Object.keys(stored).sort()).toEqual(['playerIds','rosterSha256','savedAt','schema']);
  await shortlist.getByRole('tab',{name:'Candidate role comparison'}).click();
  const roleCompare=shortlist.getByRole('region',{name:'Shortlist role comparison'});
  await expect(roleCompare.getByRole('row').filter({hasText:'Native Player'})).toContainText('47/100');
  await roleCompare.getByRole('button',{name:'Use viewed player as reference'}).click();
  await expect(roleCompare).toContainText('Reference player: Native Player');
  await expect(roleCompare.getByRole('row').filter({hasText:'Native Player'})).toContainText('0 pts');
  await shortlist.getByRole('tab',{name:'Club-group recruitment scenario'}).click();
  await shortlist.getByLabel('Shortlisted candidate').selectOption(scoutPlayer.id);
  await expect(shortlist.getByText('This candidate already belongs to the selected observed club group.').first()).toBeVisible();
  await expect(shortlist.getByRole('button',{name:'Try in XI',exact:true})).toBeDisabled();
  await shortlist.screenshot({path:testInfo.outputPath('native-scout-club.png')});
  await shortlist.getByRole('tab',{name:'Shortlisted players'}).click();
  const shortlistFile=await nativeExport(page,()=>shortlist.getByRole('button',{name:'Export shortlist CSV'}).click());
  expect(shortlistFile.filename).toContain('shortlist');
  await shortlist.getByRole('button',{name:'Remove selected player from shortlist'}).click();
  await expect(shortlist.locator('.scout-shortlist__count')).toHaveText('0 / 50');
  await shortlist.getByRole('button',{name:'Restore saved shortlist'}).click();
  await expect(shortlist.locator('.scout-shortlist__candidates li')).toHaveCount(1);
  await shortlist.getByRole('button',{name:'View scouting report'}).click();
  await panel.getByRole('button', { name: 'Development', exact: true }).click();
  const development = panel.locator('.development-panel');
  await expect(development.locator('.development-metrics')).toContainText('47/100');
  await expect(development.getByRole('columnheader',{name:'RCA weight'})).toHaveCount(0);
  await expect(development.getByText('Actual CA',{exact:true})).toHaveCount(0);
  await development.getByRole('button', {name:'Preview priorities'}).click();
  await expect(development.getByText('5 points allocated; 0 unused.')).toBeVisible();
  await development.getByRole('button', {name:'Apply to scenario'}).click();
  await expect(development.getByRole('button',{name:'Export development report'})).toBeEnabled();
  await expect(development.getByRole('table',{name:'Development scenario comparison'}).getByRole('row',{name:/^A /})).not.toContainText('47/100 → 47/100');
  await development.getByRole('button',{name:'Scenario B',exact:true}).click();
  await expect(development.getByLabel('Proposed Passing')).toHaveValue('10');
  await development.getByLabel('Lock Passing').check();
  await expect(development.getByLabel('Proposed Passing')).toBeDisabled();
  await page.evaluate(({key,raw})=>localStorage.setItem(key,raw),{key:legacyKey,raw:legacyRaw});
  await development.locator('summary').filter({hasText:'Saved development scenarios'}).click();
  const library=development.getByRole('region',{name:'Saved development scenarios'});
  await expect(library.getByRole('button',{name:'Copy previous browser scenarios'})).toBeVisible();
  await expect(library.getByRole('button',{name:'Save scenario B'})).toBeDisabled();
  page.once('dialog',dialog=>dialog.dismiss());
  await library.getByRole('button',{name:'Copy previous browser scenarios'}).click();
  await expect(library.getByRole('button',{name:'Copy previous browser scenarios'})).toBeEnabled();
  expect(storedDevelopment).toBeNull();
  page.once('dialog',dialog=>dialog.accept());
  await library.getByRole('button',{name:'Copy previous browser scenarios'}).click();
  await expect(library.getByRole('button',{name:'Old development plan'})).toBeVisible();
  await expect(library.getByText('Source changed',{exact:true})).toBeVisible();
  await expect(development.getByLabel('Lock Passing')).toBeChecked();
  expect(await page.evaluate(key=>localStorage.getItem(key),legacyKey)).toBe(legacyRaw);
  await development.getByLabel('Scenario name').fill('Native plan B');
  await development.getByRole('button',{name:'Save scenario B'}).click();
  await expect(development.getByRole('button',{name:'Native plan B'})).toBeVisible();
  await development.getByRole('button',{name:'Reset scenario'}).click();
  await expect(development.getByLabel('Lock Passing')).not.toBeChecked();
  page.once('dialog', dialog=>dialog.accept());
  await development.getByRole('button',{name:'Restore into scenario B'}).click();
  await expect(development.getByLabel('Lock Passing')).toBeChecked();
  const savedJson=await nativeExport(page,()=>development.getByRole('button',{name:'Export scenario JSON'}).click());
  expect(savedJson.filename).toBe('managerhub-development-scenario.json');
  const json=JSON.parse(savedJson.text);
  expect(json.records[0].scenario.locked).toEqual(['passing']);
  expect(JSON.stringify(json)).not.toMatch(/actualCa|potentialAbility|hiddenPlaying/);
  await library.getByRole('button',{name:'Old development plan'}).click();
  await expect(library.getByRole('button',{name:'Restore into scenario B'})).toBeDisabled();
  await library.getByRole('button',{name:'Review scenario rebase'}).click();
  await expect(library.getByRole('region',{name:'Scenario rebase preview'})).toContainText('Target already met');
  await library.getByLabel('Scenario name').fill('Rebased native plan');
  await library.getByRole('button',{name:'Save rebased copy'}).click();
  await expect(library.getByRole('button',{name:'Rebased native plan'})).toBeVisible();
  await expect(library.getByRole('button',{name:'Old development plan'})).toBeVisible();
  await expect(development.getByLabel('Lock Passing')).toBeChecked();
  await library.getByLabel('Scenario name').fill('Duplicate native plan');
  await library.getByRole('button',{name:'Duplicate saved scenario'}).click();
  await expect(library.getByRole('button',{name:'Duplicate native plan'})).toBeVisible();
  await library.getByLabel('Scenario name').fill('Renamed native plan');
  await library.getByRole('button',{name:'Rename saved scenario'}).click();
  await expect(library.getByRole('button',{name:'Renamed native plan'})).toBeVisible();
  page.once('dialog',dialog=>dialog.accept());
  await library.getByRole('button',{name:'Delete saved scenario'}).click();
  await expect(library.getByRole('button',{name:'Renamed native plan'})).toHaveCount(0);
  const libraryBackup=await nativeExport(page,()=>library.getByRole('button',{name:'Export all saved scenarios'}).click());
  expect(libraryBackup.filename).toBe('managerhub-development-library-backup-v1.json');
  const whole=JSON.parse(libraryBackup.text);
  expect(whole.kind).toBe('development_library');
  expect(whole.sha256).toBe(createHash('sha256').update(whole.raw).digest('hex'));
  expect(JSON.parse(whole.raw).records.length).toBeGreaterThanOrEqual(2);
  const imported={...json,records:[{...json.records[0],id:'native-import-1',name:'Imported native plan'}]};
  const importRaw=JSON.stringify(imported);
  const importArchive={...whole,raw:importRaw,sha256:createHash('sha256').update(importRaw).digest('hex')};
  await library.getByLabel('Import scenario JSON').setInputFiles({name:'scenario.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify({...importArchive,sha256:'f'.repeat(64)}))});
  await expect(library.getByText('Import rejected. Use a compatible JSON', {exact:false})).toBeVisible();
  await library.getByLabel('Import scenario JSON').setInputFiles({name:'scenario.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(importArchive))});
  await expect(library.getByRole('button',{name:'Confirm scenario import'})).toBeVisible();
  await expect(library.getByRole('button',{name:'Imported native plan'})).toHaveCount(0);
  await library.getByRole('button',{name:'Confirm scenario import'}).click();
  await expect(library.getByRole('button',{name:'Imported native plan'})).toBeVisible();
  await expect(development.getByLabel('Lock Passing')).toBeChecked();
  expect(await page.evaluate(key=>localStorage.getItem(key),legacyKey)).toBe(legacyRaw);
  await library.getByRole('button',{name:'Native plan B'}).click();
  await library.screenshot({path:testInfo.outputPath('native-development-library.png')});
  const libraryAxe=await new AxeBuilder({page}).include('.development-library').withTags(['wcag2a','wcag2aa','wcag21a','wcag21aa']).analyze();
  expect(libraryAxe.violations.map(item=>({id:item.id,nodes:item.nodes.map(node=>node.target)}))).toEqual([]);

  await development.locator('summary').filter({hasText:'Saved development scenarios'}).click();
  const csv=await nativeExport(page,()=>development.getByRole('button',{name:'Export development report'}).click());
  expect(csv.filename).toBe('managerhub-development-report.csv');
  const text=csv.text;
  expect(text).toContain('Native Player');
  expect(text).not.toMatch(/CA value|PA value|Advisory RCA/);
  const developmentAxe = await new AxeBuilder({page}).include('.development-panel').withTags(['wcag2a','wcag2aa','wcag21a','wcag21aa']).analyze();
  expect(developmentAxe.violations.map(item=>({id:item.id,nodes:item.nodes.map(node=>node.target)}))).toEqual([]);
  await page.getByRole('button',{name:'Switch to light mode'}).click();
  await expect(page.locator('html')).toHaveAttribute('data-theme','light');
  await page.getByRole('button',{name:'Switch language to Vietnamese'}).click();
  await expect(development.getByText('Phát triển theo vai trò',{exact:true})).toBeVisible();
  await expect(development.getByText('Phương án giả định',{exact:true})).toBeVisible();
  const vietnameseLibrary=development.locator('summary').filter({hasText:'Kịch bản phát triển đã lưu'});
  await vietnameseLibrary.click();
  await expect(development.getByRole('button',{name:'Native plan B'})).toBeVisible();
  await expect(development.locator('.development-library')).toContainText('trên thiết bị này');
  await development.locator('.development-library').screenshot({path:testInfo.outputPath('native-development-library-light-vi.png')});
  const lightAxe = await new AxeBuilder({page}).include('.development-panel').withTags(['wcag2a','wcag2aa','wcag21a','wcag21aa']).analyze();
  expect(lightAxe.violations.map(item=>({id:item.id,nodes:item.nodes.map(node=>node.target)}))).toEqual([]);
  await vietnameseLibrary.click();
  await page.getByRole('button',{name:/English|tiếng Anh/i}).click();
  await page.getByRole('button',{name:'Switch to dark mode'}).click();

  await panel.getByRole('button',{name:'Profile',exact:true}).click();
  await expect(development).toHaveCount(0);
  await panel.getByRole('button', { name: 'Editor mode', exact: true }).click();
  await panel.getByText('Native draft editor', { exact: true }).click();
  const ability = panel.getByRole('region', { name: 'Native ability diagnostics' });
  await expect(ability).toBeVisible();
  await expect(ability.getByRole('row', { name: /^Actual CA/ })).toContainText('130');
  await expect(ability.getByLabel('Auto match CA with RCA')).toBeDisabled();
  await panel.getByLabel('Draft field', { exact: true }).selectOption('actualCa');
  await panel.getByLabel('Proposed value', { exact: true }).fill('180');
  await panel.getByRole('button', { name: 'Queue draft field' }).click();
  await panel.getByRole('button', { name: 'Preview changes', exact: true }).click();
  await expect(ability.getByRole('row', { name: /^Actual CA/ })).toContainText('180');
  await expect(ability.getByRole('row', { name: /^Actual PA/ })).toContainText('160');
  await expect(ability.getByText('RCA diagnostics reflect the proposed values.')).toBeVisible();
  await panel.getByRole('button', { name: 'Apply native draft' }).click();
  await expect(panel.getByText('Native draft fields: 1')).toBeVisible();
  await panel.getByText('Native draft editor', { exact: true }).click();
  await expect(ability.getByRole('row', { name: /^Actual CA/ })).toContainText('180');
  await expect(ability.getByRole('columnheader', { name: 'Proposed value' })).toHaveCount(0);
  await panel.getByText('Native draft editor',{exact:true}).click();
  await panel.getByRole('button',{name:'Development',exact:true}).click();
  await expect(development.getByRole('columnheader',{name:'RCA weight'})).toBeVisible();
  await development.locator('summary').filter({hasText:'Ability & Reputation'}).click();
  await expect(development.getByText('Draft CA',{exact:true})).toBeVisible();
  await expect(development.getByText('180',{exact:true})).toBeVisible();
  await development.locator('summary').filter({hasText:'Saved development scenarios'}).click();
  await expect(development.getByRole('button',{name:'Native plan B'})).toBeVisible();
  await expect(development.getByRole('button',{name:'Rebased native plan'})).toBeVisible();
  await expect(development.getByRole('button',{name:'Copy previous browser scenarios'})).toHaveCount(0);

  await panel.getByRole('button', { name: 'Realism mode', exact: true }).click();
  await expect(ability).toHaveCount(0);
  await expect(panel.getByText('180', { exact: true })).toHaveCount(0);
  await panel.getByRole('button', { name: 'Editor mode', exact: true }).click();
  await panel.getByRole('button', { name: 'Discard native drafts' }).click();
  await panel.getByRole('button', { name: 'Confirm discard' }).click();
  await panel.getByRole('button', { name: 'Realism mode', exact: true }).click();
  await page.goto('/#/overview');
  await expect(panel.locator('.native-save-selection__identities')).toHaveCount(0);
  await panel.getByRole('button', { name: 'Browse indexed identities' }).click();
  await expect(panel.locator('.native-save-selection__identities')).toBeVisible();
  await expect(panel.getByText('Managed club: Native Club')).toBeVisible();
  await panel.getByRole('button', { name: 'Close selected file' }).click();
  await expect(page.locator('.file-drop')).toBeVisible();

  const bytes = await buildSyntheticFm2013Save({ compressed: true });
  await page.locator('.file-drop input[type="file"]').setInputFiles({ name: 'browser.fm', mimeType: 'application/octet-stream', buffer: Buffer.from(bytes) });
  await expect(panel.getByRole('button', { name: 'Unload browser session' })).toBeVisible();
  await expect(panel.getByRole('button', { name: 'Open local .fm' })).toBeDisabled();
  await page.getByRole('button', { name: 'Save database on this browser' }).click();
  await expect(page.getByRole('button', { name: 'Remove saved database' }).first()).toBeVisible();
  await panel.getByRole('button', { name: 'Unload browser session' }).click();
  await expect(panel.getByRole('button', { name: 'Open local .fm' })).toBeEnabled();
  await panel.getByRole('button', { name: 'Open local .fm' }).click();
  await expect(panel).toContainText('career.fm');
  await expect(page.locator('.file-drop')).toHaveCount(0);
  await expect(panel.getByRole('alert')).toContainText('Native file inspection failed');
  await panel.getByRole('button', { name: 'Close selected file' }).click();
  const cacheList = page.getByRole('list', { name: 'Saved offline saves' });
  await expect(cacheList).toContainText('browser.fm');
  const rebuild = cacheList.getByRole('button', {name:'Rebuild from original .fm'});
  const expected = createHash('sha256').update(bytes).digest('hex');
  await page.evaluate(sha256 => {
    const probe = (window as unknown as {__mhCacheProbe:{expected:string;recordReads:number}}).__mhCacheProbe;
    probe.expected = sha256;
    // Observe IndexedDB transactions, not merely the final UI. A rebuild must never read the body store.
    const original = IDBDatabase.prototype.transaction;
    IDBDatabase.prototype.transaction = function(storeNames, ...args) {
      if (this.name === 'managerhub-save-db' && (typeof storeNames === 'string' ? [storeNames] : storeNames).includes('save-db-records')) {
        probe.recordReads++;
        throw new Error('Decoded cache bodies must not be opened during native rebuild');
      }
      return original.call(this, storeNames, ...args);
    };
  }, expected);
  await expect(rebuild).toBeEnabled();
  await rebuild.click();
  await expect(rebuild).toBeEnabled(); // native picker cancelled; cached item stays visible
  await page.evaluate(() => { (window as unknown as {__mhCacheProbe:{action:string}}).__mhCacheProbe.action='mismatch'; });
  await rebuild.click();
  await expect(panel.getByRole('alert')).toContainText('does not match the saved SHA-256');
  await expect(cacheList).toContainText('browser.fm');
  await page.evaluate(() => { (window as unknown as {__mhCacheProbe:{action:string}}).__mhCacheProbe.action='match'; });
  await rebuild.click();
  await expect(panel.getByText('recovered.fm', {exact:true})).toBeVisible();
  await expect(page.locator('.file-drop')).toHaveCount(0);
  await panel.getByRole('button', {name:'Close selected file'}).click();
  await expect(cacheList).toContainText('browser.fm');
  expect(await page.evaluate(() => (window as unknown as {__mhCacheProbe:{requests:string[];recordReads:number}}).__mhCacheProbe)).toMatchObject({requests:[expected,expected,expected],recordReads:0});
});
