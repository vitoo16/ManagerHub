import { expect, test } from '@playwright/test';
import { ATTRIBUTE_LABELS } from '../../packages/domain/src/player-import';
import { analyzeRoles, scoreRole } from '../../packages/domain/src/player-analysis';
import { getRoleDutyProfile } from '../../packages/domain/src/football-role-registry';
import { abilitySnapshot } from '../native/ability-oracle.mjs';
import { HIDDEN_KEYS, POSITION_KEYS } from '../../apps/web/src/features/player-attribute-fields';
import { buildSyntheticFm2013Save } from '../../packages/domain/src/fm2013-offline/synthetic';

test('native shell shares mode and managed club, disposes private records and excludes browser sources', async ({ page }) => {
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
    Object.defineProperty(window, 'isTauri', { value: true });
    Object.defineProperty(window, '__TAURI_EVENT_PLUGIN_INTERNALS__', { value: { unregisterListener: () => undefined } });
    Object.defineProperty(window, '__TAURI_INTERNALS__', { value: {
      transformCallback: () => 1,
      invoke: async (command: string, args: Record<string, unknown> = {}) => {
        if (command === 'plugin:event|listen') return 1;
        if (command === 'plugin:event|unlisten' || command === 'cancel_selection') return;
        if (command === 'selected_save') return selected;
        if (command === 'pick_save') {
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
  await expect(page.locator('.saved-decoded-library')).toContainText('browser.fm');
});
