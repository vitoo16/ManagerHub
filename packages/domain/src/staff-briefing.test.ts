import { beforeAll, describe, expect, it } from 'vitest';
import { buildStaffBriefing, createStaffBriefingCsv, staffBriefingFilename } from './staff-briefing';
import { decodeFm2013Save, saveDatabaseToPlayerDataset, type DecodedSaveDatabase } from './fm2013-offline';
import { buildSyntheticFm2013Save } from './fm2013-offline/synthetic';
import { optimizeSquad } from './squad-optimizer';
import { createDefaultSquadPlans } from './squad-scenarios';
import { defaultTacticalScenario } from './tactical-state';

let database: DecodedSaveDatabase;
beforeAll(async () => { database = await decodeFm2013Save(await buildSyntheticFm2013Save(), { fileName: 'club.fm' }); });
const plan = createDefaultSquadPlans().A;
const scenario = defaultTacticalScenario(plan.formation);

describe('read-only staff briefing', () => {
  it('composes four perspectives from one selected club and exports only source-labelled metrics', () => {
    const roster = saveDatabaseToPlayerDataset(database, 'editor', { clubUid: database.clubs[0]!.uid });
    const solution = optimizeSquad(roster.players, plan.formation, plan);
    const report = buildStaffBriefing(roster, plan, 'A', solution, scenario, database)!;
    expect(report.sections.map(item => item.id)).toEqual(['assistant', 'scout', 'development', 'director']);
    const csv = createStaffBriefingCsv(report);
    expect(csv).toContain('"decoded_save"');
    expect(csv).toContain('"FM2013"');
    expect(csv).toContain('"GBP/week"');
    expect(csv).not.toContain('Actual CA');
    expect(csv).not.toContain('Potential Ability');
    const realism = saveDatabaseToPlayerDataset(database, 'realism', { clubUid: database.clubs[0]!.uid });
    expect(buildStaffBriefing(realism, plan, 'A', optimizeSquad(realism.players, plan.formation, plan), scenario, database)).toEqual(report);
  });
  it('rejects wrong or unselected save context and preserves unknown finance for a player export', () => {
    const all = saveDatabaseToPlayerDataset(database, 'realism');
    expect(buildStaffBriefing(all, plan, 'A', null, scenario, database)).toBeNull();
    const roster = saveDatabaseToPlayerDataset(database, 'realism', { clubUid: database.clubs[0]!.uid });
    expect(buildStaffBriefing({ ...roster, saveId: 'other' }, plan, 'A', null, scenario, database)).toBeNull();
    const exported = { ...roster, source: 'game_export' as const, fileName: '=CELL()' };
    const report = buildStaffBriefing(exported, plan, 'A', null, scenario, null)!;
    expect(report.sections.find(item => item.id === 'director')?.metrics.every(item => item.value === null)).toBe(true);
    expect(createStaffBriefingCsv(report)).toContain("'=CELL()");
    expect(staffBriefingFilename('../club.fm')).toBe('ManagerHub-club-staff-briefing.csv');
  });
});
