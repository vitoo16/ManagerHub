import { readFile } from 'node:fs/promises';
import AxeBuilder from '@axe-core/playwright';
import { expect, test } from '@playwright/test';
import { buildSyntheticFm2013LangDb } from '../../packages/domain/src/fm2013-offline/lang-db';
import { buildSyntheticFm2013Save, SYNTHETIC_TEST_HMAC_KEY } from '../../packages/domain/src/fm2013-offline/synthetic';

// Test-only PE fixture exercises the same explicit authorization UI as real input.
function buildSyntheticAuthorizationExecutable(): Buffer {
  const bytes = Buffer.alloc(4_500_000);
  bytes.write('MZ', 0, 'ascii');
  const pe = 0x80;
  bytes.writeUInt32LE(pe, 0x3c);
  bytes.set([0x50, 0x45, 0, 0], pe);
  bytes.writeUInt16LE(1, pe + 6);
  bytes.writeUInt16LE(0xe0, pe + 20);
  bytes.writeUInt16LE(0x10b, pe + 24);
  bytes.writeUInt32LE(0x400000, pe + 24 + 28);
  const section = pe + 24 + 0xe0;
  bytes.writeUInt32LE(0x2000, section + 8);
  bytes.writeUInt32LE(0x2074000, section + 12);
  bytes.writeUInt32LE(0x2000, section + 16);
  bytes.writeUInt32LE(0x1000, section + 20);
  const keyOffset = 0x1000 + 0xbe0;
  for (let i = 0; i < 16; i++) bytes[keyOffset + i] = SYNTHETIC_TEST_HMAC_KEY[i * 2]!;
  return bytes;
}

const WCAG_AA_TAGS = ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'];

function summarizeViolations(violations: Awaited<ReturnType<AxeBuilder['analyze']>>['violations']) {
  return violations.map(({ id, impact, help, nodes }) => ({
    id,
    impact,
    help,
    nodes: nodes.map(({ target, failureSummary }) => ({ target, failureSummary }))
  }));
}

test('complete offline FM2013 save workflow: decode, explore, Realism/Editor isolation, Player Lab, Squad Planner, and browser persistence', async ({ page }) => {
  test.setTimeout(90_000);
  const saveBytes = await buildSyntheticFm2013Save({
    compressed: true,
    family: 'afe',
    gameVersion: '13.3.3f359652',
    managerName: 'Alex Mercer'
  });

  // 1. Open ManagerHub -> Load a .fm save directly from Overview (zero CSV/HTML/FMRTE)
  await page.goto('/');
  await page.locator('.hero').getByRole('button', { name: 'Load a .fm save' }).click();
  await expect(page.getByRole('heading', { name: 'Save Library' })).toBeVisible();

  await page.locator('.file-drop input[type="file"]').setInputFiles({
    name: 'northbridge-career.fm',
    mimeType: 'application/octet-stream',
    buffer: Buffer.from(saveBytes)
  });

  // 2. Verify full offline decoded database explorer appears immediately
  const explorer = page.locator('.save-db-explorer');
  await expect(explorer).toBeVisible({ timeout: 20_000 });
  await expect(explorer).toContainText('northbridge-career.fm');
  await expect(explorer).toContainText('FM2013 13.3.3');
  await expect(explorer).toContainText('Exact EOF verified');
  await expect(explorer).toContainText('Read-only · Original .fm unchanged');
  await expect(explorer).toContainText('Alex Mercer · Northbridge');

  // 3. Realism mode (default): CA and PA columns MUST be hidden
  const modeGroup = explorer.getByRole('group', { name: 'Display mode' });
  await expect(modeGroup.getByRole('button', { name: 'Realism mode' })).toHaveAttribute('aria-pressed', 'true');
  await expect(explorer.locator('thead th', { hasText: /^CA$/ })).toHaveCount(0);
  await expect(explorer.locator('thead th', { hasText: /^PA$/ })).toHaveCount(0);
  await expect(explorer.locator('tbody')).toContainText('Owen Shaw');
  await expect(explorer.locator('tbody')).toContainText('Sam Cooper');
  await expect(explorer.locator('tbody')).toContainText('On loan from: Harbor City');

  // 4. Explore all persisted football database tabs
  await explorer.getByRole('tab', { name: /Clubs & Finances/ }).click();
  await expect(explorer.locator('tbody')).toContainText('Northbridge Athletic');
  await expect(explorer.locator('tbody')).toContainText('£45.00M');
  await expect(explorer.locator('tbody')).toContainText('£18.50M');
  await expect(explorer.locator('tbody')).toContainText('1892');

  await explorer.getByRole('tab', { name: /Staff & Managers/ }).click();
  await expect(explorer.locator('tbody')).toContainText('Alex Mercer');
  await expect(explorer.locator('tbody')).toContainText('Human manager');

  await explorer.getByRole('tab', { name: /Teams/ }).click();
  await expect(explorer.locator('tbody')).toContainText('First Team');

  await explorer.getByRole('tab', { name: /Stadiums/ }).click();
  await expect(explorer.locator('tbody')).toContainText('Northbridge Park');
  await expect(explorer.locator('tbody')).toContainText('Inline in save');
  await expect(explorer.locator('tbody')).toContainText('55,000');

  await explorer.getByRole('tab', { name: /Nations/ }).click();
  await expect(explorer.locator('tbody')).toContainText('England');
  await expect(explorer.locator('tbody')).toContainText('Spain');

  await explorer.getByRole('tab', { name: /Competitions/ }).click();
  await expect(explorer.locator('tbody')).toContainText('Premier Synthetic Division');
  await expect(explorer.locator('tbody')).toContainText('Inline in save');

  // 5. Switch to Editor mode -> verified CA and PA columns appear
  await explorer.getByRole('tab', { name: /Players/ }).click();
  await modeGroup.getByRole('button', { name: 'Editor mode' }).click();
  await expect(modeGroup.getByRole('button', { name: 'Editor mode' })).toHaveAttribute('aria-pressed', 'true');
  await expect(explorer.locator('thead th', { hasText: /^CA$/ })).toBeVisible();
  await expect(explorer.locator('thead th', { hasText: /^PA$/ })).toBeVisible();
  const toolbar = page.locator('.active-save-toolbar');
  await toolbar.locator('input[accept=".exe"]').setInputFiles({
    name: 'synthetic-test-only.exe', mimeType: 'application/octet-stream',
    buffer: buildSyntheticAuthorizationExecutable()
  });
  await expect(toolbar).toContainText('HMAC-SHA512');
  const owenRow = explorer.locator('tbody tr', { hasText: 'Owen Shaw' });
  await expect(owenRow).toContainText('168');
  await expect(owenRow).toContainText('182');

  // 6. Open Owen Shaw directly in Player Lab (ZERO CSV step)
  await owenRow.getByRole('button', { name: 'Open in Player Lab' }).click();
  await expect(page.getByRole('heading', { name: 'Player Lab' })).toBeVisible();
  await expect(page.getByRole('heading', { name: 'Owen Shaw' })).toBeVisible();
  await expect(page.locator('.scout-metrics')).toContainText('168');
  await expect(page.locator('.scout-metrics')).toContainText('182');
  await expect(page.locator('.scout-metrics')).toContainText('Decoded from save · Verified');
  const reportTabs = page.getByRole('tablist', { name: 'Player report' });
  await expect(page.getByText('Contract & physical profile')).toHaveCount(0);
  await reportTabs.getByRole('tab', { name: 'Contract & positions' }).click();
  await expect(page.getByText('Contract & physical profile')).toBeVisible();
  await expect(page.getByText('£145,000')).toBeVisible();
  await expect(page.getByText('Positional familiarity (1–20)')).toBeVisible();
  await reportTabs.getByRole('tab', { name: 'Personality & hidden traits' }).click();
  await expect(page.getByText('Hidden attributes & personality (Editor mode)')).toBeVisible();
  await expect(page.getByText('Professionalism')).toBeVisible();

  // 7. Toggle Realism mode inside Player Lab -> CA, PA & hidden personality immediately redacted
  await page.locator('.decoded-save-bar').getByRole('button', { name: 'Realism mode' }).click();
  await expect(page.locator('.scout-metrics')).toContainText('Hidden in Realism mode');
  await expect(page.locator('.scout-metrics')).not.toContainText('168');
  await expect(page.locator('.scout-metrics')).not.toContainText('182');
  await expect(page.getByText('Switch to Editor mode to view decoded Actual CA', { exact: false })).toBeVisible();
  await expect(page.getByText('Professionalism', { exact: true })).toHaveCount(0);

  // 8. Navigate to Squad Planner -> managed club XI solved directly from .fm save
  await page.keyboard.press('Control+k');
  await page.getByRole('dialog', { name: 'Quick navigation' }).getByRole('button', { name: /Squad Planner/ }).click();
  await expect(page.getByRole('heading', { name: 'Squad Planner' })).toBeVisible();
  await expect(page.locator('.squad-decoded-bar')).toContainText('northbridge-career.fm');
  await expect(page.getByText('Starting eleven ready').first()).toBeVisible();
  await page.getByRole('tablist', { name: 'Squad planner sections' }).getByRole('tab', { name: 'Tactical Lab', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Tactical Lab' })).toBeVisible();

  // 9. Persist decoded database in browser IndexedDB (never saving raw .fm), reload, and reopen
  await page.keyboard.press('Control+k');
  await page.getByRole('dialog', { name: 'Quick navigation' }).getByRole('button', { name: /Save Library/ }).click();
  await expect(explorer).toBeVisible();
  await explorer.getByRole('button', { name: 'Save database on this browser' }).click();
  await expect(page.getByRole('list', { name: 'Saved offline saves' })).toContainText('northbridge-career.fm');

  await page.reload();
  await expect(page.getByRole('list', { name: 'Saved offline saves' })).toContainText('northbridge-career.fm');
  await page.getByRole('list', { name: 'Saved offline saves' }).getByRole('button', { name: 'Open save' }).click();
  await expect(page.locator('.save-db-explorer')).toContainText('northbridge-career.fm');
  await expect(page.locator('.save-db-explorer tbody')).toContainText('Owen Shaw');
});

test('multi-save isolation across compressed AFE and uncompressed FMF, VI/EN toggle, and WCAG 2.2 AA compliance', async ({ page }) => {
  test.setTimeout(90_000);
  const saveAlpha = await buildSyntheticFm2013Save({
    compressed: true,
    family: 'afe',
    managerName: 'Alex Mercer'
  });
  const saveBeta = await buildSyntheticFm2013Save({
    compressed: false,
    family: 'fmf',
    managerName: 'Elena Vance',
    clubs: [
      {
        uid: 9901,
        fullName: 'Valeria Sporting',
        shortName: 'Valeria',
        nationRow: 1,
        yearFounded: 1911,
        balanceGbp: 31_000_000,
        transferBudgetGbp: 12_000_000,
        weeklyWageBudgetGbp: 610_000,
        reputation: 7900
      },
      {
        uid: 9902,
        fullName: 'Riverton FC',
        shortName: 'Riverton',
        nationRow: 0,
        yearFounded: 1920,
        balanceGbp: 14_000_000,
        transferBudgetGbp: 5_000_000,
        weeklyWageBudgetGbp: 300_000,
        reputation: 6800
      }
    ],
    players: [
      {
        uid: 30001,
        firstName: 'Marco',
        lastName: 'Reyes',
        birthDoy: 60,
        birthYear: 1990,
        nationRow: 1,
        clubRow: 0,
        ca: 171,
        pa: 185,
        rep: 8100,
        wageGbp: 120_000,
        marketValueGbp: 19_000_000,
        heightCm: 179,
        weightKg: 74,
        squadNumber: 10,
        positions: { AMC: 20, MC: 18, ST: 15 },
        baseAttr: 16,
        hiddenBase: 15,
        personality: [14, 17, 13, 16, 18, 12, 14, 6]
      }
    ]
  });

  await page.goto('/#/saves');
  await page.locator('.file-drop input[type="file"]').setInputFiles({
    name: 'alpha-compressed.fm',
    mimeType: 'application/octet-stream',
    buffer: Buffer.from(saveAlpha)
  });
  const explorer = page.locator('.save-db-explorer');
  await expect(explorer).toContainText('alpha-compressed.fm');
  await expect(explorer).toContainText('Owen Shaw');

  // Upload second uncompressed FMF save and confirm strict isolation (no Alpha data leaks)
  await page.locator('.file-drop input[type="file"]').setInputFiles({
    name: 'beta-uncompressed.fm',
    mimeType: 'application/octet-stream',
    buffer: Buffer.from(saveBeta)
  });
  await expect(explorer).toContainText('beta-uncompressed.fm');
  await expect(explorer).toContainText('FMF (raw)');
  await expect(explorer).toContainText('Research-only decode · Not independently verified');
  await expect(explorer).toContainText('Elena Vance · Valeria');
  await expect(explorer.locator('tbody')).toContainText('Marco Reyes');
  await expect(explorer.locator('tbody')).not.toContainText('Owen Shaw');

  // Switch back to Alpha via multi-save switcher
  await explorer.getByLabel('Switch active save').selectOption({ label: 'alpha-compressed.fm (14 Players)' });
  await expect(explorer).toContainText('alpha-compressed.fm');
  await expect(explorer.locator('tbody')).toContainText('Owen Shaw');
  await expect(explorer.locator('tbody')).not.toContainText('Marco Reyes');

  // Verify VI / EN localization
  await page.locator('.language-switch button[lang="vi"]').click();
  await expect(explorer).toContainText('Đã giải mã ngoại tuyến từ FM2013');
  await expect(explorer).toContainText('Chế độ Thực tế (Realism)');
  await page.locator('.language-switch button[lang="en"]').click();
  await expect(explorer).toContainText('Decoded offline from FM2013');

  // Verify WCAG 2.2 A/AA zero violations with decoded save active in both dark and light themes
  const waitWorkspaceSettled = async () => {
    await expect(page.locator('[data-animate="workspace"]')).toHaveCSS('opacity', '1');
    await expect(page.locator('[data-animate="workspace"] .file-drop, [data-animate="workspace"] .scout-identity, [data-animate="workspace"] .squad-decoded-bar').first()).toHaveCSS('opacity', '1');
  };
  for (const theme of ['dark', 'light'] as const) {
    if (theme === 'light') {
      await page.getByRole('button', { name: 'Switch to light mode' }).click();
      await expect(page.locator('.file-drop')).toHaveCSS('background-color', 'rgb(255, 255, 255)');
    }
    await expect(page.locator('html')).toHaveAttribute('data-theme', theme);
    await waitWorkspaceSettled();

    // Save Library with decoded database explorer
    const saveResults = await new AxeBuilder({ page }).withTags(WCAG_AA_TAGS).analyze();
    expect(summarizeViolations(saveResults.violations), `Save Library (${theme}) WCAG`).toEqual([]);

    // Player Lab with decoded player profile
    await page.keyboard.press('Control+k');
    await page.getByRole('dialog', { name: 'Quick navigation' }).getByRole('button', { name: /Player Lab/ }).click();
    await expect(page.getByRole('heading', { name: 'Player Lab' })).toBeVisible();
    await waitWorkspaceSettled();
    const playerResults = await new AxeBuilder({ page }).withTags(WCAG_AA_TAGS).analyze();
    expect(summarizeViolations(playerResults.violations), `Player Lab (${theme}) WCAG`).toEqual([]);

    // Squad Planner with decoded club squad
    await page.keyboard.press('Control+k');
    await page.getByRole('dialog', { name: 'Quick navigation' }).getByRole('button', { name: /Squad Planner/ }).click();
    await expect(page.getByRole('heading', { name: 'Squad Planner' })).toBeVisible();
    await waitWorkspaceSettled();
    const squadResults = await new AxeBuilder({ page }).withTags(WCAG_AA_TAGS).analyze();
    expect(summarizeViolations(squadResults.violations), `Squad Planner (${theme}) WCAG`).toEqual([]);

    // Return to Save Library for next theme iteration
    if (theme === 'dark') {
      await page.keyboard.press('Control+k');
      await page.getByRole('dialog', { name: 'Quick navigation' }).getByRole('button', { name: /Save Library/ }).click();
      await expect(explorer).toBeVisible();
      await waitWorkspaceSettled();
    }
  }
});

test('P0 unified SaveSession (S01-S08): non-remounting continuity, decoupled club filter, mode-independent shortlist, lang_db, Undo/Redo, and experimental Save As .fm roundtrip', async ({ page }) => {
  test.setTimeout(120_000);
  const saveBytes = await buildSyntheticFm2013Save({
    compressed: true,
    family: 'afe',
    gameVersion: '13.3.3f359652',
    managerName: 'Alex Mercer'
  });
  const langDbBytes = await buildSyntheticFm2013LangDb();

  const navigateTo = async (label: RegExp) => {
    await page.keyboard.press('Control+k');
    await page.getByRole('dialog', { name: 'Quick navigation' }).getByRole('button', { name: label }).click();
  };

  // 1. Load save once -> verify global ActiveSaveToolbar appears
  await page.goto('/#/saves');
  await page.locator('.file-drop input[type="file"]').setInputFiles({
    name: 'northbridge-career.fm',
    mimeType: 'application/octet-stream',
    buffer: Buffer.from(saveBytes)
  });

  const toolbar = page.getByRole('region', { name: 'Active save session' });
  const explorer = page.locator('.save-db-explorer');
  await expect(toolbar).toBeVisible({ timeout: 20_000 });
  await expect(toolbar).toContainText('northbridge-career.fm');
  await expect(toolbar).not.toContainText('HMAC-SHA512');

  // 2. Attach lang_db.dat via global toolbar (Gate B)
  await toolbar.locator('input[accept=".dat"]').setInputFiles({
    name: 'lang_db.dat',
    mimeType: 'application/octet-stream',
    buffer: Buffer.from(langDbBytes)
  });
  await expect(toolbar).toContainText('lang_db');

  // 3. S01 & S02: Set search query in Save Library, visit Player Lab -> Squad Planner -> Overview -> Save Library, verify NO remount
  const searchInput = explorer.getByPlaceholder('Search database…');
  await searchInput.fill('Owen');
  await expect(explorer.locator('tbody tr')).toHaveCount(1);

  await navigateTo(/Player Lab/);
  await expect(page.getByRole('heading', { name: 'Player Lab' })).toBeVisible();
  await expect(toolbar).toBeVisible();

  // 4. S03 (AUD-03): Change Player Lab local club filter to Harbor City -> Squad Planner global managed club stays Northbridge
  const playerClubSelect = page.locator('.decoded-save-bar select');
  await playerClubSelect.selectOption({ label: 'Harbor City (2)' });
  await expect(toolbar.getByLabel('Global managed club').locator('option:checked')).toContainText('Northbridge (12)');

  await navigateTo(/Squad Planner/);
  await expect(page.getByRole('heading', { name: 'Squad Planner' })).toBeVisible();
  await expect(page.locator('.squad-decoded-bar')).toContainText('Northbridge');
  await expect(page.getByText('Starting eleven ready').first()).toBeVisible();

  // Return to Player Lab and restore Northbridge filter -> verify S04 mode-independent Scouting Shortlist persistence
  await navigateTo(/Player Lab/);
  await playerClubSelect.selectOption({ label: 'Northbridge (12)' });
  await page.getByPlaceholder('Search player, team, position…').fill('Owen');
  await page.getByRole('button', { name: /Owen Shaw/ }).click();
  await toolbar.getByRole('group', { name: 'Global display mode' }).getByRole('button', { name: 'Editor mode' }).click();
  await expect(page.locator('.scout-metrics')).toContainText('168');

  const shortlistRegion = page.getByRole('region', { name: 'Scouting shortlist' });
  await shortlistRegion.getByRole('button', { name: 'Add selected player to shortlist' }).click();
  await shortlistRegion.getByRole('button', { name: 'Save shortlist locally' }).click();
  await expect(shortlistRegion).toContainText('Shortlist saved on this browser for this exact player export.');

  // Switch to Realism mode -> remove from session -> restore saved shortlist -> must succeed across modes with zero CA/PA leak!
  await toolbar.getByRole('group', { name: 'Global display mode' }).getByRole('button', { name: 'Realism mode' }).click();
  await expect(page.locator('.scout-metrics')).toContainText('Hidden in Realism mode');
  await shortlistRegion.getByRole('button', { name: 'Remove selected player from shortlist' }).click();
  await expect(shortlistRegion).toContainText('0 / 50');
  await shortlistRegion.getByRole('button', { name: 'Restore saved shortlist' }).click();
  await expect(shortlistRegion).toContainText('Saved shortlist restored.');
  await expect(shortlistRegion).toContainText('1 / 50');

  // Visit Overview and return to Save Library -> confirm SaveDatabaseExplorer kept 'Owen' search without remounting!
  await navigateTo(/Overview/);
  await expect(toolbar).toBeVisible();
  await navigateTo(/Save Library/);
  await expect(searchInput).toHaveValue('Owen');
  await searchInput.fill('');

  // 5. S06 & S08: Switch to Editor mode -> Edit Owen Shaw + Club Finances -> Test Undo/Redo -> experimental Save As .fm roundtrip
  await toolbar.getByRole('group', { name: 'Global display mode' }).getByRole('button', { name: 'Editor mode' }).click();
  await toolbar.locator('input[accept=".exe"]').setInputFiles({
    name: 'synthetic-test-only.exe',
    mimeType: 'application/octet-stream',
    buffer: buildSyntheticAuthorizationExecutable()
  });
  await expect(toolbar).toContainText('HMAC-SHA512');
  const owenRow = explorer.locator('tbody tr', { hasText: 'Owen Shaw' });
  await owenRow.getByRole('button', { name: 'Edit' }).click();

  const modal = page.getByRole('dialog');
  await expect(modal).toContainText('Edit player · Owen Shaw');

  // S05: Verify WCAG 2.2 AA compliance on the open FMRTE13 Editor Modal
  const modalAxe = await new AxeBuilder({ page }).include('.editor-modal').withTags(WCAG_AA_TAGS).analyze();
  expect(summarizeViolations(modalAxe.violations), 'SaveEntityEditorModal WCAG').toEqual([]);

  await modal.getByLabel('Actual CA (1–200)').fill('191');
  await modal.getByLabel('Actual PA (1–200)').fill('198');
  const sectionTabs = modal.getByRole('tablist', { name: 'Player editor sections' });
  await sectionTabs.getByRole('tab', { name: 'Active Contract' }).click();
  await expect(modal.getByLabel('Weekly wage (£)')).toBeVisible();
  await expect(modal.getByLabel('Contract expiry')).toBeVisible();
  await expect(modal.getByLabel('Actual CA (1–200)')).toHaveCount(0);
  await sectionTabs.getByRole('tab', { name: 'Personality (1–20)' }).click();
  await expect(modal.getByLabel('Professionalism', { exact: true })).toBeVisible();
  await sectionTabs.getByRole('tab', { name: 'Hidden Playing Traits (1–20)' }).click();
  await expect(modal.getByLabel('Consistency', { exact: true })).toBeVisible();
  await sectionTabs.getByRole('tab', { name: 'Ability & Reputation' }).click();
  await expect(modal.getByLabel('Draft CA (1–200)')).toHaveValue('191');
  await expect(modal.getByLabel('Draft PA (1–200)')).toHaveValue('198');
  await modal.getByRole('tab', { name: 'Quick presets' }).click();
  await modal.getByRole('button', { name: 'Inspire morale' }).click();
  await expect(modal.getByRole('button', { name: 'Apply preset to draft' })).toBeEnabled();
  await modal.getByRole('button', { name: 'Apply preset to draft' }).click();
  await modal.getByRole('button', { name: 'Done' }).click();
  await expect(modal).toHaveCount(0);

  await expect(owenRow).toContainText('191');
  await expect(owenRow).toContainText('198');
  await expect(toolbar).toContainText('unsaved edits');

  // Verify Undo & Redo on global toolbar
  await toolbar.getByRole('button', { name: 'Undo last edit' }).click();
  await toolbar.getByRole('button', { name: 'Undo last edit' }).click();
  await expect(owenRow).toContainText('191');
  await expect(owenRow).toContainText('182');
  await toolbar.getByRole('button', { name: 'Redo edit' }).click();
  await toolbar.getByRole('button', { name: 'Redo edit' }).click();
  await expect(owenRow).toContainText('198');

  // Edit Northbridge Athletic club balance to £120M
  await explorer.getByRole('tab', { name: /Clubs & Finances/ }).click();
  const northbridgeRow = explorer.locator('tbody tr', { hasText: 'Northbridge Athletic' });
  await northbridgeRow.getByRole('button', { name: 'Edit' }).click();
  await expect(modal).toContainText('Edit club & finances · Northbridge Athletic');
  await modal.getByLabel('Balance (£)').fill('120000000');
  await modal.getByRole('button', { name: 'Done' }).click();
  await expect(northbridgeRow).toContainText('£120.00M');

  // Open Save As .fm modal -> verify diff preview -> download experimental .fm -> re-import & verify roundtrip!
  await toolbar.getByRole('button', { name: 'Save As .fm' }).click();
  await expect(modal).toContainText('Save As .fm (Experimental Offline Copy)');
  await expect(modal).toContainText('HMAC-SHA512 signing key ready');
  await expect(modal.locator('tbody')).toContainText('Owen Shaw');
  await expect(modal.locator('tbody')).toContainText('Northbridge');
  await expect(modal.locator('tbody')).toContainText('120000000');

  const downloadPromise = page.waitForEvent('download');
  await modal.getByRole('button', { name: 'Download experimental Save As .fm' }).click();
  const download = await downloadPromise;
  expect(download.suggestedFilename()).toBe('northbridge-career-edited.fm');
  const downloadedPath = await download.path();
  expect(downloadedPath).toBeTruthy();
  const patchedBytes = await readFile(downloadedPath!);
  await expect(modal).toHaveCount(0);

  // Accept confirm prompt when loading the newly exported .fm over dirty draft
  page.once('dialog', dialog => dialog.accept());
  await page.locator('.file-drop input[type="file"]').setInputFiles({
    name: 'northbridge-career-edited.fm',
    mimeType: 'application/octet-stream',
    buffer: patchedBytes
  });

  await expect(explorer).toContainText('northbridge-career-edited.fm');
  await expect(explorer).toContainText('Exact EOF verified');
  await expect(northbridgeRow).toContainText('£120.00M');
  await explorer.getByRole('tab', { name: /Players/ }).click();
  await expect(explorer.locator('tbody tr', { hasText: 'Owen Shaw' })).toContainText('191');
  await expect(explorer.locator('tbody tr', { hasText: 'Owen Shaw' })).toContainText('198');
});

test('browser cache stores immutable source rather than dirty editor projection (R01)', async ({ page }) => {
  const bytes = await buildSyntheticFm2013Save({ compressed: true, family: 'afe' });
  await page.goto('/#/saves');
  await page.locator('.file-drop input[type="file"]').setInputFiles({
    name: 'cache-source.fm', mimeType: 'application/octet-stream', buffer: Buffer.from(bytes)
  });
  const toolbar = page.getByRole('region', { name: 'Active save session' });
  const explorer = page.locator('.save-db-explorer');
  await expect(toolbar).toBeVisible({ timeout: 20_000 });
  await toolbar.getByRole('group', { name: 'Global display mode' }).getByRole('button', { name: 'Editor mode' }).click();
  const row = explorer.locator('tbody tr', { hasText: 'Owen Shaw' });
  const originalText = (await row.innerText()).replace(/\s+/g, ' ').trim();
  await row.getByRole('button', { name: 'Edit' }).click();
  const modal = page.getByRole('dialog');
  await modal.getByLabel('Actual CA (1–200)').fill('199');
  await modal.getByRole('button', { name: 'Done' }).click();
  await expect(row).toContainText('199');
  await explorer.getByRole('button', { name: 'Save database on this browser' }).click();
  await expect(explorer.getByRole('button', { name: 'Remove saved database' })).toBeVisible();
  await page.reload();
  await page.getByRole('button', { name: 'Open save', exact: true }).click();
  await expect(toolbar).toBeVisible();
  await toolbar.getByRole('group', { name: 'Global display mode' }).getByRole('button', { name: 'Editor mode' }).click();
  await expect(row).toHaveText(originalText, { useInnerText: true });
  await page.keyboard.press('Control+k');
  await page.getByRole('dialog', { name: 'Quick navigation' }).getByRole('button', { name: /Squad Planner/ }).click();
  const tabs = page.getByRole('tablist', { name: 'Squad planner sections' });
  await tabs.getByRole('tab', { name: 'Set pieces' }).click();
  await expect(page.getByRole('heading', { name: 'Set piece planning' })).toBeVisible();
  await page.getByLabel('Set piece routine').selectOption('corner-defend');
  await expect(page.getByLabel('Choose specialist · Aerial marker')).toBeVisible();
  await expect(toolbar).not.toContainText('unsaved edits');
});

test('restored save reattaches exact original bytes without discarding draft or history', async ({ page }) => {
  const bytes = await buildSyntheticFm2013Save({ compressed: true, family: 'afe', gameVersion: '13.3.3f359652' });
  await page.goto('/#/saves');
  await page.locator('.file-drop input[type="file"]').setInputFiles({
    name: 'reattach.fm', mimeType: 'application/octet-stream', buffer: Buffer.from(bytes)
  });
  const toolbar = page.getByRole('region', { name: 'Active save session' });
  const explorer = page.locator('.save-db-explorer');
  await expect(toolbar).toBeVisible({ timeout: 20_000 });
  await explorer.getByRole('button', { name: 'Save database on this browser' }).click();
  await expect(explorer.getByRole('button', { name: 'Remove saved database' })).toBeVisible();
  await page.reload();
  await page.getByRole('button', { name: 'Open save', exact: true }).click();
  await expect(toolbar).toBeVisible();
  await toolbar.getByRole('group', { name: 'Global display mode' }).getByRole('button', { name: 'Editor mode' }).click();
  const row = explorer.locator('tbody tr', { hasText: 'Owen Shaw' });
  await row.getByRole('button', { name: 'Edit' }).click();
  const dialog = page.getByRole('dialog');
  await dialog.getByLabel('Actual CA (1–200)').fill('199');
  await dialog.getByRole('button', { name: 'Done' }).click();
  await expect(toolbar).toContainText('1 unsaved edits');
  await toolbar.getByRole('button', { name: 'Save As .fm' }).click();
  await expect(dialog).toContainText('restored without its original .fm bytes');
  await expect(dialog.getByRole('button', { name: 'Download experimental Save As .fm' })).toBeDisabled();
  await dialog.getByRole('button', { name: 'Done' }).click();

  let confirmations = 0;
  page.on('dialog', async prompt => { confirmations += 1; await prompt.dismiss(); });
  await toolbar.locator('input[accept=".fm"]').setInputFiles({
    name: 'same-content-renamed.fm', mimeType: 'application/octet-stream', buffer: Buffer.from(bytes)
  });
  await expect(toolbar.getByRole('button', { name: 'Switch .fm' })).toBeEnabled({ timeout: 20_000 });
  expect(confirmations).toBe(0);
  await expect(row).toContainText('199');
  await toolbar.getByRole('button', { name: 'Undo last edit' }).click();
  await expect(row).toContainText('168');
  await toolbar.getByRole('button', { name: 'Redo edit' }).click();
  await expect(row).toContainText('199');

  const different = await buildSyntheticFm2013Save({ managerName: 'Different career' });
  await toolbar.locator('input[accept=".fm"]').setInputFiles({
    name: 'different-career.fm', mimeType: 'application/octet-stream', buffer: Buffer.from(different)
  });
  await expect.poll(() => confirmations).toBe(1);
  await expect(toolbar.getByRole('button', { name: 'Switch .fm' })).toBeEnabled();
  await expect(toolbar).toContainText('reattach.fm');
  await expect(row).toContainText('199');
});

test('cancel from Player Lab preserves the active source and ignores a pending worker', async ({ page }) => {
  const bytes = await buildSyntheticFm2013Save({ compressed: true, family: 'afe' });
  await page.goto('/#/saves');
  await page.locator('.file-drop input[type="file"]').setInputFiles({
    name: 'active-career.fm', mimeType: 'application/octet-stream', buffer: Buffer.from(bytes)
  });
  const toolbar = page.getByRole('region', { name: 'Active save session' });
  await expect(toolbar).toBeVisible({ timeout: 20_000 });
  await page.keyboard.press('Control+k');
  await page.getByRole('dialog', { name: 'Quick navigation' }).getByRole('button', { name: /Player Lab/ }).click();
  await expect(page.getByRole('heading', { name: 'Player Lab' })).toBeVisible();

  await page.evaluate(() => {
    const post = Worker.prototype.postMessage;
    Worker.prototype.postMessage = function (message: unknown, ...args: unknown[]) {
      if (typeof message === 'object' && message !== null && 'file' in message &&
          message.file instanceof File && message.file.name === 'cancel-next.fm') return;
      Reflect.apply(post, this, [message, ...args]);
    };
  });
  await toolbar.locator('input[accept=".fm"]').setInputFiles({
    name: 'cancel-next.fm', mimeType: 'application/octet-stream', buffer: Buffer.from(bytes)
  });
  const cancel = page.getByRole('button', { name: 'Cancel decode' });
  await expect(cancel).toBeVisible();
  await cancel.click();
  await expect(cancel).toHaveCount(0);
  await expect(toolbar).toContainText('active-career.fm');
  await expect(toolbar.getByRole('button', { name: 'Switch .fm' })).toBeEnabled();
  await expect(page.getByRole('heading', { name: 'Player Lab' })).toBeVisible();
});

test('legacy decoded browser cache without source provenance is rejected (R01)', async ({ page }) => {
  const bytes = await buildSyntheticFm2013Save({ compressed: true, family: 'afe' });
  await page.goto('/#/saves');
  await page.locator('.file-drop input[type="file"]').setInputFiles({
    name: 'legacy-cache.fm', mimeType: 'application/octet-stream', buffer: Buffer.from(bytes)
  });
  const explorer = page.locator('.save-db-explorer');
  await expect(explorer).toBeVisible({ timeout: 20_000 });
  await explorer.getByRole('button', { name: 'Save database on this browser' }).click();
  await expect(explorer.getByRole('button', { name: 'Remove saved database' })).toBeVisible();

  // Emulate a cache created by the old editor candidate, preserving its contents.
  await page.evaluate(() => new Promise<void>((resolve, reject) => {
    const open = indexedDB.open('managerhub-save-db');
    open.onerror = () => reject(open.error);
    open.onsuccess = () => {
      const db = open.result;
      const tx = db.transaction('save-db-records', 'readwrite');
      const store = tx.objectStore('save-db-records');
      const cursor = store.openCursor();
      cursor.onsuccess = () => {
        const row = cursor.result;
        if (row) {
          const value = row.value;
          delete value.sourceKind;
          row.update(value);
          row.continue();
        }
      };
      tx.oncomplete = () => { db.close(); resolve(); };
      tx.onerror = () => { db.close(); reject(tx.error); };
    };
  }));
  await page.reload();
  await page.getByRole('button', { name: 'Open save', exact: true }).click();
  await expect(page.getByText('Saved database provenance is unverified. Remove this browser cache and reopen the original .fm file.')).toBeVisible();
  await expect(page.getByRole('region', { name: 'Active save session' })).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Remove saved database' })).toBeVisible();
});


test('compact player attribute groups retain draft editing and undo/redo', async ({ page }) => {
  const bytes = await buildSyntheticFm2013Save({ compressed: true, family: 'afe' });
  await page.goto('/#/saves');
  await page.locator('.file-drop input[type="file"]').setInputFiles({
    name: 'attribute-groups.fm', mimeType: 'application/octet-stream', buffer: Buffer.from(bytes)
  });
  const toolbar = page.getByRole('region', { name: 'Active save session' });
  const explorer = page.locator('.save-db-explorer');
  await expect(toolbar).toBeVisible({ timeout: 20_000 });
  await toolbar.getByRole('group', { name: 'Global display mode' }).getByRole('button', { name: 'Editor mode' }).click();
  const row = explorer.locator('tbody tr', { hasText: 'Owen Shaw' });
  const openAttributes = async () => {
    await row.getByRole('button', { name: 'Edit' }).click();
    const dialog = page.getByRole('dialog');
    await dialog.getByRole('tab', { name: 'Attributes' }).click();
    return dialog;
  };
  let dialog = await openAttributes();
  for (const name of ['Technical', 'Mental', 'Physical', 'Goalkeeping']) {
    await dialog.getByLabel('Attribute group', { exact: true }).selectOption(name);
    await expect(dialog.getByRole('group', { name, exact: true })).toBeVisible();
    await expect(dialog.locator('.mh-attribute-group')).toHaveCount(1);
  }
  await dialog.getByLabel('Attribute group', { exact: true }).selectOption('Technical');
  const technical = dialog.getByRole('group', { name: 'Technical', exact: true });
  const finishing = technical.getByRole('spinbutton', { name: 'Finishing', exact: true });
  await expect(finishing).toBeEnabled();
  const original = await finishing.inputValue();
  const changed = original === '20' ? '19' : '20';
  await finishing.fill(changed);
  await expect(finishing).toHaveValue(changed);
  await expect(finishing).toHaveAttribute('data-attribute-tier', changed === '20' ? 'maximum' : 'excellent');
  const attributeAxe = await new AxeBuilder({ page }).include('.editor-modal').withTags(WCAG_AA_TAGS).analyze();
  expect(summarizeViolations(attributeAxe.violations), 'Grouped editor attributes WCAG').toEqual([]);
  await dialog.getByRole('button', { name: 'Done' }).click();
  await toolbar.getByRole('button', { name: 'Undo last edit' }).click();
  dialog = await openAttributes();
  await expect(dialog.getByRole('spinbutton', { name: 'Finishing', exact: true })).toHaveValue(original);
  await dialog.getByRole('button', { name: 'Done' }).click();
  await toolbar.getByRole('button', { name: 'Redo edit' }).click();
  dialog = await openAttributes();
  await expect(dialog.getByRole('spinbutton', { name: 'Finishing', exact: true })).toHaveValue(changed);
});


test('editor record navigation shares a single draft across player and club records', async ({ page }) => {
  const bytes = await buildSyntheticFm2013Save({ compressed: true, family: 'afe' });
  await page.goto('/#/saves');
  await page.locator('.file-drop input[type="file"]').setInputFiles({
    name: 'editor-records.fm', mimeType: 'application/octet-stream', buffer: Buffer.from(bytes)
  });
  const toolbar = page.getByRole('region', { name: 'Active save session' });
  await expect(toolbar).toBeVisible({ timeout: 20_000 });
  await toolbar.getByRole('button', { name: 'Editor mode' }).click();
  const row = page.locator('.save-db-explorer tbody tr', { hasText: 'Owen Shaw' });
  await row.getByRole('button', { name: 'Edit' }).click();
  const dialog = page.getByRole('dialog');
  const records = dialog.getByRole('group', { name: 'Open records' });
  await expect(records.getByRole('button', { name: /Owen Shaw/ })).toHaveAttribute('aria-pressed', 'true');
  await dialog.getByLabel('Actual CA (1–200)').fill('191');
  await dialog.getByLabel('Record type').selectOption('club');
  await dialog.getByLabel('Find record by name or UID').fill('Northbridge');
  await dialog.getByRole('group', { name: 'Matching records' }).getByRole('button', { name: /Northbridge Athletic/ }).click();
  await expect(dialog).toContainText('Edit club & finances · Northbridge Athletic');
  const clubTab = records.locator('button[aria-pressed]').filter({ hasText: 'Northbridge Athletic' });
  const playerTab = records.locator('button[aria-pressed]').filter({ hasText: 'Owen Shaw' });
  await expect(clubTab).toHaveAttribute('aria-pressed', 'true');
  await expect(clubTab).toBeFocused();
  await dialog.getByLabel('Balance (£)').fill('120000000');
  await playerTab.click();
  await expect(dialog.getByLabel('Draft CA (1–200)')).toHaveValue('191');
  await dialog.getByLabel('Find record by name or UID').fill('#9001');
  await dialog.getByRole('group', { name: 'Matching records' }).getByRole('button', { name: /Northbridge Athletic/ }).click();
  await expect(records.locator('button[aria-pressed]')).toHaveCount(2);
  await expect(dialog.getByLabel('Balance (£)')).toHaveValue('120000000');
  await records.getByRole('button', { name: /Close record Northbridge Athletic/ }).click();
  await expect(playerTab).toBeFocused();
  await expect(records.getByRole('button', { name: /Northbridge Athletic/ })).toHaveCount(0);
  await dialog.getByRole('button', { name: 'Done' }).click();
  await expect(row).toContainText('191');
  await toolbar.getByRole('button', { name: 'Undo last edit' }).click();
  await expect(row).toContainText('191');
  await toolbar.getByRole('button', { name: 'Undo last edit' }).click();
  await expect(row).toContainText('168');
  await toolbar.getByRole('button', { name: 'Redo edit' }).click();
  await toolbar.getByRole('button', { name: 'Redo edit' }).click();
  await expect(row).toContainText('191');
  await toolbar.getByRole('button', { name: 'Realism mode' }).click();
  await expect(row.getByRole('button', { name: 'Edit' })).toHaveCount(0);
});


test('Classic Editor shares Quick Edit records and draft state across workspaces and clears records in Realism', async ({ page }) => {
  const bytes = await buildSyntheticFm2013Save({ compressed: true, family: 'afe' });
  await page.goto('/#/editor');
  await expect(page.getByRole('heading', { name: 'Classic Editor', exact: true })).toBeVisible();
  await expect(page.getByText('Open a decoded FM2013 save in Save Library to use Classic Editor.')).toBeVisible();
  await page.getByRole('button', { name: 'Save Library', exact: true }).click();
  await page.locator('.file-drop input[type="file"]').setInputFiles({
    name: 'classic-workbench.fm', mimeType: 'application/octet-stream', buffer: Buffer.from(bytes)
  });
  const toolbar = page.getByRole('region', { name: 'Active save session' });
  await expect(toolbar).toBeVisible({ timeout: 20_000 });
  await toolbar.getByRole('button', { name: 'Editor mode' }).click();
  await page.locator('.save-db-explorer tbody tr', { hasText: 'Owen Shaw' }).getByRole('button', { name: 'Edit' }).click();
  const dialog = page.getByRole('dialog');
  await dialog.getByLabel('Actual CA (1–200)').fill('191');
  await dialog.getByRole('button', { name: 'Open in Classic Editor' }).click();
  await expect(dialog).toHaveCount(0);
  const editor = page.locator('.editor-workspace-body');
  await expect(editor.getByLabel('Draft CA (1–200)')).toHaveValue('191');
  await editor.getByLabel('Record type').selectOption('club');
  await editor.getByLabel('Find record by name or UID').fill('Northbridge');
  await editor.getByRole('group', { name: 'Matching records' }).getByRole('button', { name: /Northbridge Athletic/ }).click();
  await editor.getByLabel('Balance (£)').fill('120000000');
  await page.keyboard.press('Control+k');
  await page.getByRole('dialog', { name: 'Quick navigation' }).getByRole('button', { name: 'Overview' }).click();
  await expect(page.locator('.editor-workspace-body')).toHaveCount(0);
  await page.keyboard.press('Control+k');
  await page.getByRole('dialog', { name: 'Quick navigation' }).getByRole('button', { name: 'Classic Editor' }).click();
  await expect(editor.getByLabel('Balance (£)')).toHaveValue('120000000');
  await editor.getByRole('group', { name: 'Open records' }).locator('button[aria-pressed]').filter({ hasText: 'Owen Shaw' }).click();
  await expect(editor.getByLabel('Draft CA (1–200)')).toHaveValue('191');
  await toolbar.getByRole('button', { name: 'Realism mode' }).click();
  await expect(editor).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Enable Editor mode' })).toBeVisible();
  await page.getByRole('button', { name: 'Enable Editor mode' }).click();
  await expect(editor.getByRole('group', { name: 'Open records' })).toHaveCount(0);
  await expect(editor.getByLabel('Actual CA (1–200)')).toHaveCount(0);
});


test('mass edit requires explicit fields and confirmation and leaves PA and morale unchanged for CA-only edits', async ({ page }) => {
  const bytes = await buildSyntheticFm2013Save({ compressed: true, family: 'afe' });
  await page.goto('/#/saves');
  await page.locator('.file-drop input[type="file"]').setInputFiles({
    name: 'mass-explicit.fm', mimeType: 'application/octet-stream', buffer: Buffer.from(bytes)
  });
  const toolbar = page.getByRole('region', { name: 'Active save session' });
  await expect(toolbar).toBeVisible({ timeout: 20_000 });
  await toolbar.getByRole('button', { name: 'Editor mode' }).click();
  const row = page.locator('.save-db-explorer tbody tr', { hasText: 'Owen Shaw' });
  await row.getByRole('button', { name: 'Edit' }).click();
  const dialog = page.getByRole('dialog');
  const beforePa = await dialog.getByLabel('Actual PA (1–200)').inputValue();
  const beforeMorale = await dialog.getByLabel('Morale (1–20)').inputValue();
  await dialog.getByRole('button', { name: 'Done' }).click();
  await toolbar.getByRole('button', { name: 'Presets & Mass Edit' }).click();
  const apply = dialog.getByRole('button', { name: 'Apply mass edit to draft' });
  await expect(apply).toBeDisabled();
  await dialog.getByLabel('Filter by club', { exact: true }).selectOption('all');
  await dialog.getByLabel('Optional Actual CA (1–200)').fill('190');
  page.once('dialog', prompt => prompt.dismiss());
  await apply.click();
  await expect(toolbar.getByRole('button', { name: 'Undo last edit' })).toBeDisabled();
  page.once('dialog', prompt => prompt.accept());
  await apply.click();
  await expect(toolbar.getByRole('button', { name: 'Undo last edit' })).toBeEnabled();
  await dialog.getByRole('button', { name: 'Done' }).click();
  await row.getByRole('button', { name: 'Edit' }).click();
  await expect(dialog.getByLabel('Draft CA (1–200)')).toHaveValue('190');
  await expect(dialog.getByLabel('Actual PA (1–200)')).toHaveValue(beforePa);
  await expect(dialog.getByLabel('Morale (1–20)')).toHaveValue(beforeMorale);
});


test('advanced club mass edit previews exact targets and skips unchanged or unavailable fields', async ({ page }) => {
  const bytes = await buildSyntheticFm2013Save({ compressed: true, family: 'afe' });
  await page.goto('/#/saves');
  await page.locator('.file-drop input[type="file"]').setInputFiles({
    name: 'mass-club.fm', mimeType: 'application/octet-stream', buffer: Buffer.from(bytes)
  });
  const toolbar = page.getByRole('region', { name: 'Active save session' });
  await expect(toolbar).toBeVisible({ timeout: 20_000 });
  await toolbar.getByRole('button', { name: 'Editor mode' }).click();
  await toolbar.getByRole('button', { name: 'Presets & Mass Edit' }).click();
  const dialog = page.getByRole('dialog');
  const undo = toolbar.getByRole('button', { name: 'Undo last edit' });
  await dialog.getByRole('button', { name: 'Inspire squad' }).click();
  await expect(dialog.getByRole('heading', { name: /Preset change preview/ })).toBeVisible();
  await expect(undo).toBeDisabled();
  await dialog.getByRole('button', { name: 'Cancel', exact: true }).click();
  await expect(undo).toBeDisabled();
  await dialog.getByRole('button', { name: 'Inspire squad' }).click();
  await dialog.getByRole('button', { name: 'Apply preset to draft' }).click();
  await expect(undo).toBeEnabled();
  await dialog.getByRole('button', { name: 'Done' }).click();
  await undo.click();
  await toolbar.getByRole('button', { name: 'Presets & Mass Edit' }).click();
  await dialog.getByRole('tab', { name: 'Club fields' }).click();
  await dialog.getByLabel('Field to change').selectOption('balanceGbp');
  await dialog.getByLabel('New integer value').fill('120000000');
  const apply = dialog.getByRole('button', { name: 'Apply mass edit to draft' });
  await expect(apply).toBeDisabled();
  await dialog.getByLabel('Filter records by name, club, nation or UID').fill('Northbridge Athletic');
  const preview = dialog.getByRole('table', { name: 'Mass edit change preview' });
  await expect(preview.locator('tbody tr')).toHaveCount(1);
  await expect(preview).toContainText('120000000');
  page.once('dialog', prompt => prompt.accept());
  await apply.click();
  await expect(toolbar.getByRole('button', { name: 'Undo last edit' })).toBeEnabled();
  await expect(apply).toBeDisabled();
  await dialog.getByRole('button', { name: 'Done' }).click();
  await page.locator('.save-db-explorer').getByRole('tab', { name: /Clubs/ }).click();
  await page.locator('.save-db-explorer tbody tr', { hasText: 'Northbridge Athletic' }).getByRole('button', { name: 'Edit' }).click();
  await expect(dialog.getByLabel('Balance (£)')).toHaveValue('120000000');
});


test('player profile drafts and preset previews preserve unrelated ability fields', async ({ page }) => {
  const bytes = await buildSyntheticFm2013Save({ compressed: true, family: 'afe' });
  await page.goto('/#/saves');
  await page.locator('.file-drop input[type="file"]').setInputFiles({
    name: 'player-profile.fm', mimeType: 'application/octet-stream', buffer: Buffer.from(bytes)
  });
  const toolbar = page.getByRole('region', { name: 'Active save session' });
  await expect(toolbar).toBeVisible({ timeout: 20_000 });
  await toolbar.getByRole('button', { name: 'Editor mode' }).click();
  const row = page.locator('.save-db-explorer tbody tr', { hasText: 'Owen Shaw' });
  await row.getByRole('button', { name: 'Edit' }).click();
  const modal = page.getByRole('dialog');
  const tabs = modal.getByRole('tablist', { name: 'Player editor sections' });
  const ca = await modal.getByLabel('Actual CA (1–200)').inputValue();
  const pa = await modal.getByLabel('Actual PA (1–200)').inputValue();
  await modal.getByLabel('Home reputation').fill('7000');
  await tabs.getByRole('tab', { name: 'Profile' }).click();
  await expect(modal.locator('.editor-profile-grid')).toContainText('Owen Shaw');
  await expect(modal.locator('.editor-profile-grid')).toContainText('Not decoded');
  const height = modal.getByLabel('Height (cm)');
  const weight = modal.getByLabel('Weight (kg)');
  await height.fill('');
  await height.pressSequentially('200');
  await height.press('Enter');
  await expect(height).toBeFocused();
  await expect(height).toHaveValue('200');
  await weight.fill('');
  await weight.pressSequentially('100');
  await weight.press('Enter');
  await expect(weight).toHaveValue('100');
  await tabs.getByRole('tab', { name: 'Quick presets' }).click();
  const matchPreset = modal.getByRole('button', { name: 'Match CA to PA' });
  await matchPreset.focus();
  await matchPreset.press('Enter');
  const previewHeading = modal.getByRole('heading', { name: 'Preset change preview (1)' });
  await expect(previewHeading).toBeFocused();
  await expect(modal.getByRole('cell', { name: 'Actual CA', exact: true })).toBeVisible();
  await modal.getByRole('button', { name: 'Cancel', exact: true }).click();
  await expect(matchPreset).toBeFocused();
  await tabs.getByRole('tab', { name: 'Ability & Reputation' }).click();
  await expect(modal.getByLabel('Actual CA (1–200)')).toHaveValue(ca);
  await expect(modal.getByLabel('Actual PA (1–200)')).toHaveValue(pa);
  await modal.getByRole('button', { name: 'Done' }).click();
  await toolbar.getByRole('button', { name: 'Undo last edit' }).click();
  await toolbar.getByRole('button', { name: 'Redo edit' }).click();
  await row.getByRole('button', { name: 'Edit' }).click();
  await tabs.getByRole('tab', { name: 'Profile' }).click();
  await expect(modal.getByLabel('Height (cm)')).toHaveValue('200');
  await expect(modal.getByLabel('Weight (kg)')).toHaveValue('100');
  await tabs.getByRole('tab', { name: 'Quick presets' }).click();
  await matchPreset.click();
  await modal.getByRole('button', { name: 'Apply preset to draft' }).click();
  await expect(matchPreset).toBeFocused();
  await tabs.getByRole('tab', { name: 'Ability & Reputation' }).click();
  await expect(modal.getByLabel('Draft CA (1–200)')).toHaveValue(pa);
  await expect(modal.getByLabel('Actual PA (1–200)')).toHaveValue(pa);
  await modal.getByRole('button', { name: 'Done' }).click();
  await toolbar.getByRole('button', { name: 'Undo last edit' }).click();
  await row.getByRole('button', { name: 'Edit' }).click();
  await expect(modal.getByLabel('Actual CA (1–200)')).toHaveValue(ca);
  await modal.getByLabel('Home reputation').fill('7100');
  await page.locator('.editor-modal-backdrop').click({ position: { x: 2, y: 2 } });
  await expect(modal).toHaveCount(0);
  await row.getByRole('button', { name: 'Edit' }).click();
  await expect(modal.getByLabel('Home reputation')).toHaveValue('7100');
  await modal.getByRole('button', { name: 'Done' }).click();
  await page.locator('.language-switch button[lang="vi"]').click();
  await row.getByRole('button', { name: 'Chỉnh sửa' }).click();
  await modal.getByRole('tab', { name: 'Mẫu nhanh' }).click();
  await modal.getByRole('button', { name: 'Hưng phấn tinh thần' }).click();
  await expect(modal.getByRole('cell', { name: 'Trận cầu lớn', exact: true })).toBeVisible();
});


test('compact RCA remains unavailable and manual editor development cannot create a save transaction', async ({ page }) => {
  const bytes = await buildSyntheticFm2013Save({ compressed: true, family: 'afe' });
  await page.goto('/#/saves');
  await page.locator('.file-drop input[type="file"]').setInputFiles({
    name: 'development-isolation.fm', mimeType: 'application/octet-stream', buffer: Buffer.from(bytes)
  });
  const toolbar = page.getByRole('region', { name: 'Active save session' });
  await expect(toolbar).toBeVisible({ timeout: 20_000 });
  await toolbar.getByRole('button', { name: 'Editor mode' }).click();
  await page.locator('.save-db-explorer tbody tr', { hasText: 'Owen Shaw' }).getByRole('button', { name: 'Edit' }).click();
  const dialog = page.getByRole('dialog');
  const ca = await dialog.getByLabel('Actual CA (1–200)').inputValue();
  const pa = await dialog.getByLabel('Actual PA (1–200)').inputValue();
  await expect(dialog.getByRole('checkbox', { name: 'Auto match CA with RCA' })).toBeDisabled();
  await expect(dialog.locator('.ability-budget').getByText('Not verified', { exact: true })).toBeVisible();
  await expect(dialog.locator('.ability-budget .insight-line').filter({ hasText: 'Advisory RCA (research profile)' })).toBeVisible();
  await expect(dialog.locator('.ability-budget .insight-line').filter({ hasText: 'Remaining potential' })).toContainText(String(Number(pa) - Number(ca)));
  const tabs = dialog.getByRole('tablist', { name: 'Player editor sections' });
  await tabs.getByRole('tab', { name: 'Development' }).click();
  const panel = dialog.locator('.development-panel');
  await panel.getByLabel('Target position').selectOption('ST');
  await panel.getByLabel('Target role').selectOption('poacher');
  await expect(panel.getByRole('columnheader', { name: 'RCA weight' })).toBeVisible();
  const finishing = panel.getByRole('spinbutton', { name: 'Proposed Finishing', exact: true });
  const before = await finishing.inputValue();
  await finishing.fill(String(Math.min(20, Number(before) + 1)));
  await expect(panel.locator('.insight-line').filter({ hasText: 'Advisory RCA before / after' })).toBeVisible();
  await expect(toolbar.getByRole('button', { name: 'Undo last edit' })).toBeDisabled();
  await tabs.getByRole('tab', { name: 'Ability & Reputation' }).click();
  await expect(dialog.getByLabel('Actual CA (1–200)')).toHaveValue(ca);
  await expect(dialog.getByLabel('Actual PA (1–200)')).toHaveValue(pa);
  await dialog.getByRole('button', { name: 'Done' }).click();
  await toolbar.getByRole('button', { name: 'Realism mode' }).click();
  await expect(page.locator('.development-panel')).toHaveCount(0);
});


test('saved development assumptions reject stale visible inputs without editing the draft', async ({ page }) => {
  const bytes = await buildSyntheticFm2013Save({ compressed: true, family: 'afe' });
  await page.goto('/#/saves');
  await page.locator('.file-drop input[type="file"]').setInputFiles({
    name: 'stale-development.fm', mimeType: 'application/octet-stream', buffer: Buffer.from(bytes)
  });
  const toolbar = page.getByRole('region', { name: 'Active save session' });
  await expect(toolbar).toBeVisible({ timeout: 20_000 });
  await toolbar.getByRole('button', { name: 'Editor mode' }).click();
  await page.locator('.save-db-explorer tbody tr', { hasText: 'Owen Shaw' }).getByRole('button', { name: 'Edit' }).click();
  const dialog = page.getByRole('dialog');
  const tabs = dialog.getByRole('tablist', { name: 'Player editor sections' });
  await tabs.getByRole('tab', { name: 'Development' }).click();
  const panel = dialog.locator('.development-panel');
  await panel.getByLabel('Target position').selectOption('ST');
  await panel.getByLabel('Target role').selectOption('poacher');
  await panel.locator('summary').filter({ hasText: 'Saved development scenarios' }).click();
  const library = panel.getByRole('region', { name: 'Saved development scenarios' });
  await library.getByLabel('Scenario name').fill('Before edit');
  await expect(library.getByRole('button', { name: 'Save scenario A' })).toBeEnabled();
  await library.getByRole('button', { name: 'Save scenario A' }).click();
  await expect(toolbar.getByRole('button', { name: 'Undo last edit' })).toBeDisabled();
  await tabs.getByRole('tab', { name: 'Attributes' }).click();
  const finishing = dialog.getByRole('spinbutton', { name: 'Finishing', exact: true });
  const old = Number(await finishing.inputValue());
  await finishing.fill(String(old === 20 ? 19 : old + 1));
  await tabs.getByRole('tab', { name: 'Development' }).click();
  await panel.locator('summary').filter({ hasText: 'Saved development scenarios' }).click();
  await library.getByRole('button', { name: 'Before edit', exact: true }).click();
  await expect(library.getByText('Source changed', { exact: true })).toBeVisible();
  await expect(library.getByRole('button', { name: 'Restore into scenario A' })).toBeDisabled();
  await expect(library.getByRole('button', { name: 'Export scenario JSON' })).toBeEnabled();
  await library.getByRole('button', { name: 'Review scenario rebase' }).click();
  await expect(library.getByRole('region', { name: 'Scenario rebase preview' })).toBeVisible();
  await library.getByLabel('Scenario name').fill('After edit');
  await library.getByRole('button', { name: 'Save rebased copy' }).click();
  await expect(library.getByRole('button', { name: 'After edit', exact: true })).toBeVisible();
  await expect(library.getByRole('button', { name: 'Before edit', exact: true })).toBeVisible();
  await expect(library.getByText('Source changed', { exact: true })).toBeVisible();
  await expect(library.getByRole('button', { name: 'Restore into scenario A' })).toBeEnabled();
  await expect(toolbar.getByRole('button', { name: 'Undo last edit' })).toBeEnabled();
});

test('Player Lab Development hides RCA and budget diagnostics in Realism and on Editor to Realism transition', async ({ page }) => {
  const bytes = await buildSyntheticFm2013Save({ compressed: true, family: 'afe' });
  await page.goto('/#/saves');
  await page.locator('.file-drop input[type="file"]').setInputFiles({
    name: 'development-realism.fm', mimeType: 'application/octet-stream', buffer: Buffer.from(bytes)
  });
  const toolbar = page.getByRole('region', { name: 'Active save session' });
  await expect(toolbar).toBeVisible({ timeout: 20_000 });
  await page.locator('.save-db-explorer tbody tr', { hasText: 'Owen Shaw' }).getByRole('button', { name: 'Open in Player Lab' }).click();
  await page.getByRole('tablist', { name: 'Player report' }).getByRole('tab', { name: 'Development' }).click();
  const panel = page.locator('.development-panel');
  const expectRestricted = async () => {
    await expect(panel).toBeVisible();
    await expect(panel.getByRole('table', { name: 'Development attribute assumptions' })).toBeVisible();
    await expect(panel.locator('.ability-budget, .rca-provenance')).toHaveCount(0);
    await expect(panel.getByRole('columnheader', { name: /RCA/ })).toHaveCount(0);
    await expect(panel).not.toContainText(/Advisory RCA|Remaining potential|Recommended CA|Actual CA|Actual PA|Weaker foot RCA/);
  };
  await expectRestricted();
  await toolbar.getByRole('button', { name: 'Editor mode' }).click();
  await expect(panel.locator('.ability-budget')).toBeVisible();
  await expect(panel.getByRole('columnheader', { name: 'RCA weight' })).toBeVisible();
  await expect(panel.getByRole('columnheader', { name: 'Advisory RCA Δ' })).toBeVisible();
  await expect(panel.getByText('Advisory RCA (research profile)')).toBeVisible();
  await toolbar.getByRole('button', { name: 'Realism mode' }).click();
  await expectRestricted();
});

test('staff profile, contract and coaching estimate share one reversible draft', async ({ page }) => {
  const bytes = await buildSyntheticFm2013Save({ compressed: true, family: 'afe' });
  await page.goto('/#/saves');
  await page.locator('.file-drop input[type="file"]').setInputFiles({
    name: 'staff-editor.fm', mimeType: 'application/octet-stream', buffer: Buffer.from(bytes)
  });
  const toolbar = page.getByRole('region', { name: 'Active save session' });
  await expect(toolbar).toBeVisible({ timeout: 20_000 });
  await toolbar.getByRole('button', { name: 'Editor mode' }).click();
  const explorer = page.locator('.save-db-explorer');
  await explorer.getByRole('tab', { name: /Staff & Managers/ }).click();
  const row = explorer.locator('tbody tr', { hasText: 'Carlos Mendez' });
  await row.getByRole('button', { name: 'Edit' }).click();
  const modal = page.getByRole('dialog');
  const tabs = modal.getByRole('tablist', { name: 'Staff editor sections' });
  await modal.getByLabel('Home reputation').fill('8000');
  await tabs.getByRole('tab', { name: 'Profile' }).click();
  await expect(modal.locator('.editor-profile-grid')).toContainText('Carlos Mendez');
  await tabs.getByRole('tab', { name: 'Active Contract' }).click();
  await modal.getByLabel('Contract expiry').fill('2019-06-30');
  await tabs.getByRole('tab', { name: 'Coaching star estimates' }).click();
  await expect(modal).toContainText('Numeric parity has not been independently verified.');
  await tabs.getByRole('tab', { name: 'Coaching attributes' }).click();
  await expect(modal.getByLabel('Coaching Attacking')).toBeVisible();
  await tabs.getByRole('tab', { name: 'Mental & specialist attributes' }).click();
  await expect(modal.getByLabel('Physiotherapy')).toBeVisible();
  await modal.getByRole('button', { name: 'Done' }).click();
  await toolbar.getByRole('button', { name: 'Undo last edit' }).click();
  await toolbar.getByRole('button', { name: 'Redo edit' }).click();
  await row.getByRole('button', { name: 'Edit' }).click();
  await tabs.getByRole('tab', { name: 'Active Contract' }).click();
  await expect(modal.getByLabel('Contract expiry')).toHaveValue('2019-06-30');
  await modal.getByRole('button', { name: 'Done' }).click();
  await toolbar.getByRole('button', { name: 'Realism mode' }).click();
  await expect(row.getByRole('button', { name: 'Edit' })).toHaveCount(0);
});

test('club editor displays linked staff and players, and drafts season budget without altering other clubs', async ({ page }) => {
  const bytes = await buildSyntheticFm2013Save({ compressed: true, family: 'afe' });
  await page.goto('/#/saves');
  await page.locator('.file-drop input[type="file"]').setInputFiles({
    name: 'club-editor.fm', mimeType: 'application/octet-stream', buffer: Buffer.from(bytes)
  });
  const toolbar = page.getByRole('region', { name: 'Active save session' });
  await expect(toolbar).toBeVisible({ timeout: 20_000 });
  await toolbar.getByRole('button', { name: 'Editor mode' }).click();
  const explorer = page.locator('.save-db-explorer');
  await explorer.getByRole('tab', { name: /Clubs & Finances/ }).click();
  await explorer.locator('tbody tr', { hasText: 'Northbridge Athletic' }).getByRole('button', { name: 'Edit' }).click();
  const modal = page.getByRole('dialog');
  const sections = modal.getByRole('tablist', { name: 'Club editor sections' });
  await modal.getByLabel('Season transfer budget (£)').fill('90000000');
  await sections.getByRole('tab', { name: 'Profile' }).click();
  await expect(modal.locator('.editor-profile-grid')).toContainText('Northbridge Athletic');
  await sections.getByRole('tab', { name: 'Related records' }).click();
  await expect(modal.getByRole('table', { name: 'Related records' })).toContainText('Owen Shaw');
  await modal.locator('.editor-record-panel').getByLabel('Record type').selectOption('staff');
  const coach = modal.getByRole('table', { name: 'Related records' }).locator('tbody tr', { hasText: 'Carlos Mendez' });
  await coach.getByRole('button', { name: 'Edit' }).click();
  await expect(modal).toContainText('Edit staff · Carlos Mendez');
  await modal.getByRole('group', { name: 'Open records' }).locator('button[aria-pressed]').filter({ hasText: 'Northbridge Athletic' }).click();
  await expect(modal.getByLabel('Season transfer budget (£)')).toHaveValue('90000000');
  await modal.getByRole('button', { name: 'Done' }).click();
  await toolbar.getByRole('button', { name: 'Undo last edit' }).click();
  await toolbar.getByRole('button', { name: 'Redo edit' }).click();
});

test('stadium editor preserves identity and source provenance while editing capacity', async ({ page }) => {
  const bytes = await buildSyntheticFm2013Save({ compressed: true, family: 'afe' });
  await page.goto('/#/saves');
  await page.locator('.file-drop input[type="file"]').setInputFiles({
    name: 'stadium-editor.fm', mimeType: 'application/octet-stream', buffer: Buffer.from(bytes)
  });
  const toolbar = page.getByRole('region', { name: 'Active save session' });
  await expect(toolbar).toBeVisible({ timeout: 20_000 });
  await toolbar.getByRole('button', { name: 'Editor mode' }).click();
  const explorer = page.locator('.save-db-explorer');
  await explorer.getByRole('tab', { name: /Stadiums/ }).click();
  await explorer.locator('tbody tr').first().getByRole('button', { name: 'Edit' }).click();
  const modal = page.getByRole('dialog');
  const sections = modal.getByRole('tablist', { name: 'Stadium editor sections' });
  await modal.getByLabel('Capacity', { exact: true }).fill('100000');
  await sections.getByRole('tab', { name: 'Profile' }).click();
  await expect(modal.locator('.editor-profile-grid')).toContainText('Name source');
  await expect(modal.locator('.editor-profile-grid')).toContainText('Owner');
  await sections.getByRole('tab', { name: 'Stadium Capacities' }).click();
  await expect(modal.getByLabel('Capacity', { exact: true })).toHaveValue('100000');
  await expect(modal.getByLabel('Seating', { exact: true })).toHaveAttribute('max', '100000');
  await modal.getByRole('button', { name: 'Done' }).click();
  await toolbar.getByRole('button', { name: 'Undo last edit' }).click();
  await toolbar.getByRole('button', { name: 'Redo edit' }).click();
});

test('club planning uses the active save for runway and single-transfer scenarios without draft edits', async ({ page }) => {
  const bytes = await buildSyntheticFm2013Save({ compressed: true, family: 'afe' });
  await page.goto('/#/saves');
  await page.locator('.file-drop input[type="file"]').setInputFiles({
    name: 'club-planning.fm', mimeType: 'application/octet-stream', buffer: Buffer.from(bytes)
  });
  const toolbar = page.getByRole('region', { name: 'Active save session' });
  await expect(toolbar).toBeVisible({ timeout: 20_000 });
  await page.keyboard.press('Control+k');
  await page.getByRole('dialog', { name: 'Quick navigation' }).getByRole('button', { name: /Squad Planner/ }).click();
  const tabs = page.getByRole('tablist', { name: 'Squad planner sections' });
  await tabs.getByRole('tab', { name: 'Club planning' }).click();
  await expect(page.getByRole('table', { name: 'Contract runway' })).toBeVisible();
  const planning = page.getByRole('tablist', { name: 'Club planning sections' });
  await planning.getByRole('tab', { name: 'Transfer what-if' }).click();
  await page.getByLabel('Find transfer player').fill('Mateo Silva');
  await page.getByRole('combobox', { name: 'Player', exact: true }).selectOption('20001');
  await page.getByLabel('Upfront cost (£)').fill('1000000');
  await page.getByLabel('New weekly club wage (£)').fill('20000');
  await page.getByRole('button', { name: 'Evaluate transfer scenario' }).click();
  const result = page.getByRole('region', { name: 'Transfer scenario result' });
  await expect(result).toBeVisible();
  await expect(result).toContainText('12 → 13');
  await expect(result.getByRole('table', { name: 'Hypothetical starting eleven' })).toBeVisible();
  await expect(result).not.toContainText(/Actual CA|Actual PA/);
  await planning.getByRole('tab', { name: 'Youth pipeline' }).click();
  await expect(page.getByLabel('Maximum age')).toBeVisible();
  await tabs.getByRole('tab', { name: 'Set pieces' }).click();
  await expect(page.getByRole('heading', { name: 'Set piece planning' })).toBeVisible();
  await page.getByLabel('Set piece routine').selectOption('corner-defend');
  await expect(page.getByLabel('Choose specialist · Aerial marker')).toBeVisible();
  await expect(toolbar).not.toContainText('unsaved edits');
});


test('matchday plans use the shared club roster without modifying the A/B lineup or save', async ({ page }) => {
  test.setTimeout(90_000);
  const bytes = await buildSyntheticFm2013Save({ compressed: true, family: 'afe' });
  await page.goto('/#/saves');
  await page.locator('.file-drop input[type="file"]').setInputFiles({
    name: 'matchday.fm', mimeType: 'application/octet-stream', buffer: Buffer.from(bytes)
  });
  const toolbar = page.getByRole('region', { name: 'Active save session' });
  await expect(toolbar).toBeVisible({ timeout: 20_000 });
  await page.keyboard.press('Control+k');
  await page.getByRole('dialog', { name: 'Quick navigation' }).getByRole('button', { name: /Squad Planner/ }).click();
  const tabs = page.getByRole('tablist', { name: 'Squad planner sections' });
  await tabs.getByRole('tab', { name: 'Matchday Manager' }).click();
  const selection = page.getByRole('table', { name: 'Matchday selection' });
  await expect(selection).toBeVisible();
  const absence = selection.getByRole('checkbox').first();
  await absence.check();
  expect(await page.evaluate(() => Object.keys(localStorage).filter(key => key.startsWith('mh.football-workbench.v1:')))).toHaveLength(0);
  const snapshots = page.getByRole('region', { name: 'Saved workbench snapshots' });
  await snapshots.getByRole('button', { name: 'Save workbench snapshot' }).click();
  await expect(snapshots.getByRole('status')).toContainText('Workbench snapshot saved locally.');
  await absence.uncheck();
  await snapshots.getByRole('button', { name: 'Restore selected snapshot' }).click();
  await expect(absence).toBeChecked();
  const sections = page.getByRole('tablist', { name: 'Matchday sections' });
  await sections.getByRole('tab', { name: 'Leadership planning' }).click();
  await expect(page.getByRole('table', { name: 'Leadership candidates' })).toBeVisible();
  expect(await page.getByRole('combobox', { name: 'Proposed captain', exact: true }).inputValue()).not.toBe(await page.getByRole('combobox', { name: 'Proposed vice captain', exact: true }).inputValue());
  await sections.getByRole('tab', { name: 'Opposition dossier' }).click();
  await page.getByLabel('Find opponent club').fill('Harbor');
  await page.getByRole('combobox', { name: 'Opponent club', exact: true }).selectOption({ label: 'Harbor City FC' });
  await expect(page.getByRole('tabpanel', { name: 'Opposition dossier' }).getByRole('heading', { name: 'Position coverage and blockers', exact: true })).toBeVisible();
  await sections.getByRole('tab', { name: 'Plan C' }).click();
  await expect(absence).toBeChecked();
  await tabs.getByRole('tab', { name: 'Starting eleven' }).click();
  await expect(page.getByRole('list', { name: 'Assigned starting eleven' })).toBeVisible();
  await tabs.getByRole('tab', { name: 'Matchday Manager' }).click();
  await expect(absence).toBeChecked();
  await sections.getByRole('tab', { name: 'Training focus' }).click();
  await expect(page.getByRole('table', { name: 'Individual training priorities' })).toBeVisible();
  const benchmark = page.getByRole('combobox', { name: 'Training reference attribute', exact: true });
  await benchmark.selectOption('16');
  await snapshots.getByRole('button', { name: 'Save workbench snapshot' }).click();
  await expect(snapshots.getByRole('status')).toContainText('Workbench snapshot saved locally.');
  await benchmark.selectOption('10');
  await snapshots.getByRole('button', { name: 'Restore selected snapshot' }).click();
  await expect(benchmark).toHaveValue('16');
  await sections.getByRole('tab', { name: 'Post-match review' }).click();
  await page.getByLabel('Opponent name').fill('Harbor City');
  await page.getByLabel('Observed match date').fill('2013-03-01');
  await page.getByLabel('Goals for', { exact: true }).fill('2');
  const exportReview = page.getByRole('button', { name: 'Export match review as CSV' });
  await expect(exportReview).toBeDisabled();
  await page.getByLabel('Goals against', { exact: true }).fill('1');
  await page.getByLabel('Observed match notes').fill('Review the midfield spacing.');
  await snapshots.getByRole('button', { name: 'Save workbench snapshot' }).click();
  await expect(snapshots.getByRole('status')).toContainText('Workbench snapshot saved locally.');
  const originalReview = await snapshots.getByRole('combobox', { name: 'Saved snapshot', exact: true }).inputValue();
  await page.getByLabel('Observed match date').fill('2013-03-08');
  await snapshots.getByRole('button', { name: 'Save workbench snapshot' }).click();
  await expect(snapshots.getByRole('combobox', { name: 'Saved snapshot', exact: true }).locator('option')).toHaveCount(3);
  await expect(snapshots.getByRole('heading', { name: 'Saved manual review summary' })).toBeVisible();
  await expect(snapshots).toContainText('Distinct date and opponent groups');
  await snapshots.getByRole('combobox', { name: 'Saved snapshot', exact: true }).selectOption(originalReview);
  await snapshots.getByRole('button', { name: 'Restore selected snapshot' }).click();
  await expect(page.getByLabel('Observed match date')).toHaveValue('2013-03-01');
  const reviewDownload = page.waitForEvent('download');
  await exportReview.click();
  expect((await reviewDownload).suggestedFilename()).toMatch(/match-review\.csv$/);
  await sections.getByRole('tab', { name: 'Plan C' }).click();
  await expect(absence).toBeChecked();
  await tabs.getByRole('tab', { name: 'Club planning' }).click();
  const clubTabs = page.getByRole('tablist', { name: 'Club planning sections' });
  await clubTabs.getByRole('tab', { name: 'Succession and club strategy' }).click();
  await expect(page.getByRole('table', { name: 'Succession map' })).toBeVisible();
  const horizon = page.getByRole('combobox', { name: 'Planning horizon (years)', exact: true });
  await horizon.selectOption('5');
  await snapshots.getByRole('button', { name: 'Save workbench snapshot' }).click();
  await expect(snapshots.getByRole('status')).toContainText('Workbench snapshot saved locally.');
  await horizon.selectOption('1');
  await snapshots.getByRole('button', { name: 'Restore selected snapshot' }).click();
  await expect(horizon).toHaveValue('5');
  await clubTabs.getByRole('tab', { name: 'Contract runway & finances' }).click();
  await clubTabs.getByRole('tab', { name: 'Succession and club strategy' }).click();
  await expect(horizon).toHaveValue('5');
  await tabs.getByRole('tab', { name: 'Matchday Manager' }).click();
  await expect(absence).toBeChecked();
  await page.getByRole('button', { name: 'Plan B', exact: true }).click();
  await expect(absence).not.toBeChecked();
  await snapshots.getByRole('button', { name: 'View saved snapshots' }).click();
  await expect(snapshots).toContainText('No saved snapshots for this workbench source and plan.');
  await page.getByRole('button', { name: 'Plan A', exact: true }).click();
  await snapshots.getByRole('button', { name: 'View saved snapshots' }).click();
  await snapshots.getByRole('combobox', { name: 'Saved snapshot', exact: true }).selectOption({ index: 1 });
  await snapshots.getByRole('button', { name: 'Restore selected snapshot' }).click();
  await expect(absence).toBeChecked();
  const snapshotDownload=page.waitForEvent('download');
  await snapshots.getByRole('button',{name:'Export snapshot backup',exact:true}).click();
  const exported=await snapshotDownload;
  const archiveBytes=await readFile((await exported.path())!);
  expect(JSON.parse(archiveBytes.toString())).toMatchObject({storage:'browser',kind:'contingency'});
  await snapshots.getByRole('button', { name: 'Remove selected snapshot' }).click();
  await snapshots.getByRole('button', { name: 'Confirm remove snapshot' }).click();
  await expect(snapshots).toContainText('No saved snapshots for this workbench source and plan.');
  const archiveFile={name:exported.suggestedFilename(),mimeType:'application/json',buffer:archiveBytes};
  await snapshots.getByLabel('Choose snapshot archive',{exact:true}).setInputFiles(archiveFile);
  await expect(snapshots.getByText('1 new · 0 identical · 0 conflicting',{exact:true})).toBeVisible();
  await expect(snapshots).toContainText('No saved snapshots for this workbench source and plan.');
  await snapshots.getByRole('button',{name:'Confirm snapshot import',exact:true}).click();
  await expect(snapshots).toContainText('Snapshot archive imported.');
  await snapshots.getByRole('combobox',{name:'Saved snapshot',exact:true}).selectOption({index:1});
  await absence.uncheck();
  await snapshots.getByRole('button',{name:'Restore selected snapshot',exact:true}).click();
  await expect(absence).toBeChecked();
  await snapshots.getByLabel('Choose snapshot archive',{exact:true}).setInputFiles(archiveFile);
  await expect(snapshots.getByText('0 new · 1 identical · 0 conflicting',{exact:true})).toBeVisible();
  await expect(snapshots.getByRole('button',{name:'Confirm snapshot import',exact:true})).toBeDisabled();
  await snapshots.getByRole('button',{name:'Cancel',exact:true}).click();
  await tabs.getByRole('tab', { name: 'Staff briefing' }).click();
  await expect(page.getByRole('region', { name: 'Assistant Manager' })).toBeVisible();
  await expect(page.getByRole('region', { name: 'Sporting Director' })).toBeVisible();
  const download = page.waitForEvent('download');
  await page.getByRole('button', { name: 'Export staff briefing as CSV' }).click();
  expect((await download).suggestedFilename()).toMatch(/staff-briefing\.csv$/);
  await expect(toolbar).not.toContainText('unsaved edits');
});
