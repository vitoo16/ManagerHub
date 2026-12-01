import type { PlayerDataset } from './player-import';
import type { DecodedSaveDatabase } from './fm2013-offline/types';
import type { SquadPlanKey, SquadPlanConfig } from './squad-scenarios';
import type { SquadSolution } from './squad-optimizer';
import { buildClubContractRunway, buildYouthPipeline } from './club-planning';
import { reviewTacticalCautions } from './tactical-advisor';
import { tacticalScenarioForFormation, type TacticalScenario } from './tactical-scenarios';
import { encodeCsv, rosterReportFilename } from './csv';

type Metric = { readonly label: string; readonly value: number | null; readonly unit?: 'GBP/week' };
export interface StaffPerspective {
  readonly id: 'assistant' | 'scout' | 'development' | 'director';
  readonly title: string;
  readonly metrics: readonly Metric[];
  readonly limitation: string;
}

export interface StaffBriefingFacts {
  readonly cautions: number | null;
  readonly noScoredCandidate: number | null;
  readonly oneScoredCandidate: number | null;
  readonly prospects: number | null;
  readonly prospectsWithFit: number | null;
  readonly unknownAge: number | null;
  readonly contracts: {
    readonly expiringWithinYear: number;
    readonly expired: number;
    readonly missingExpiry: number;
    readonly knownWage: number;
    readonly missingWage: number;
  } | null;
}

export interface StaffBriefingContext {
  readonly source: PlayerDataset['source'];
  readonly fileName: string;
  readonly edition: string | null;
  readonly build: string | null;
  readonly verification: NonNullable<PlayerDataset['saveVerification']>;
  readonly gameDate: string | null;
  readonly clubName: string | null;
  readonly plan: SquadPlanKey;
  readonly formation: SquadPlanConfig['formation'];
}

/** Shared presentation and CSV schema; source-specific engines supply only facts. */
export function composeStaffBriefing(context: StaffBriefingContext, facts: StaffBriefingFacts) {
  const { cautions, contracts } = facts;
  const sections: readonly StaffPerspective[] = [
    { id: 'assistant', title: 'Assistant Manager', metrics: [
      { label: 'Current cautions', value: cautions },
      { label: 'Assigned starting eleven', value: cautions === null ? null : 11 }
    ], limitation: 'Rule checks on the proposed shape only; no match outcome estimate.' },
    { id: 'scout', title: 'Head Scout', metrics: [
      { label: 'Slots with no scored candidate', value: facts.noScoredCandidate },
      { label: 'Slots with one scored candidate', value: facts.oneScoredCandidate }
    ], limitation: 'Coverage counts are not a confirmed recruitment need or a feasible reserve XI.' },
    { id: 'development', title: 'Development Coach', metrics: [
      { label: 'Prospects aged 21 or younger', value: facts.prospects },
      { label: 'Prospects with observed role fit', value: facts.prospectsWithFit },
      { label: 'Unknown age', value: facts.unknownAge }
    ], limitation: 'Observed age and role fit only; future growth and minutes are not predicted.' },
    { id: 'director', title: 'Sporting Director', metrics: [
      { label: 'Expiring within 365 days', value: contracts?.expiringWithinYear ?? null },
      { label: 'Expired contracts', value: contracts?.expired ?? null },
      { label: 'Expiry dates missing', value: contracts?.missingExpiry ?? null },
      { label: 'Known player wages per week', value: contracts?.knownWage ?? null, unit: 'GBP/week' },
      { label: 'Wages missing', value: contracts?.missingWage ?? null }
    ], limitation: 'Current contract observations only; unknown wages, revenue and board allocation are not inferred.' }
  ];
  return { ...context, sections };
}

/** Compose existing domain results rather than introducing a second scouting, finance or tactics model. */
export function buildStaffBriefing(dataset: PlayerDataset, plan: SquadPlanConfig, active: SquadPlanKey,
  solution: SquadSolution | null, scenario: TacticalScenario, database: DecodedSaveDatabase | null) {
  if (dataset.source === 'decoded_save' && (dataset.clubFilterUid == null || database?.source.saveId !== dataset.saveId)) return null;
  const club = dataset.source === 'decoded_save' ? database?.clubs.find(item => item.uid === dataset.clubFilterUid) : null;
  if (dataset.source === 'decoded_save' && !club) return null;
  const cautions = reviewTacticalCautions(tacticalScenarioForFormation(scenario, plan.formation), solution);
  const diagnostics = solution?.formation === plan.formation ? solution.diagnostics : null;
  const youth = buildYouthPipeline(dataset.players, plan.formation, 21);
  const contracts = club && database ? buildClubContractRunway(database.players, club.uid, database.source.gameDate) : null;
  return composeStaffBriefing({
    source: dataset.source, fileName: dataset.fileName, edition: dataset.saveEdition ?? null,
    build: dataset.saveBuild ?? null, verification: dataset.saveVerification ?? 'provisional', gameDate: dataset.saveGameDate ?? null,
    clubName: club?.fullName ?? null, plan: active, formation: plan.formation
  }, {
    cautions: cautions?.length ?? null,
    noScoredCandidate: diagnostics?.filter(item => item.scoredCandidates === 0).length ?? null,
    oneScoredCandidate: diagnostics?.filter(item => item.scoredCandidates === 1).length ?? null,
    prospects: youth?.rows.length ?? null,
    prospectsWithFit: youth?.rows.filter(row => row.best !== null).length ?? null,
    unknownAge: youth?.unknownAge ?? null,
    contracts
  });
}

export type Briefing = ReturnType<typeof composeStaffBriefing>;
export function createStaffBriefingCsv(report: Briefing): string {
  const rows: (string | number | null)[][] = [['Source', 'Filename', 'Verification', 'Edition', 'Build', 'Game date', 'Club', 'Plan', 'Formation', 'Perspective', 'Metric', 'Value', 'Unit', 'Limitations']];
  for (const section of report.sections) for (const metric of section.metrics) rows.push([
    report.source, report.fileName, report.verification, report.edition, report.build, report.gameDate, report.clubName,
    report.plan, report.formation, section.title, metric.label, metric.value, metric.unit ?? null, section.limitation
  ]);
  return encodeCsv(rows);
}
export function staffBriefingFilename(fileName: string): string {
  return rosterReportFilename(fileName, 'staff-briefing');
}
