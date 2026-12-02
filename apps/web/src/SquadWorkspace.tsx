import { lazy, memo, Suspense, useId, useMemo, type Dispatch, type SetStateAction } from 'react';
import { useTranslation } from 'react-i18next';
import { useVisitedTabs } from './features/useVisitedTabs';
import type { OpenPlayerDataset } from './usePlayerLibrary';
import { FORMATIONS, type PlayerDataset, type SquadPlanKey, type SquadPlans, type TacticalScenarios } from '@managerhub/domain';
import type { DecodedSaveDatabase } from '@managerhub/domain/fm2013-offline';
import { Icon, SectionHeading, SectionTabs, Status, Surface } from '@managerhub/ui';
import TacticalPitch from './features/squad-planner/components/TacticalPitch';
import LineupResults from './features/squad-planner/components/LineupResults';
import SquadIssue from './features/squad-planner/components/SquadIssue';
import SquadScenarioHeader from './features/squad-planner/components/SquadScenarioHeader';
import SquadControlBar from './features/squad-planner/components/SquadControlBar';
import SquadPlanLibraryControls from './features/squad-planner/components/SquadPlanLibraryControls';
import SquadSummaryCards from './features/squad-planner/components/SquadSummaryCards';
import SquadEmptyState from './features/squad-planner/components/SquadEmptyState';
import SavedSquadRosterPicker from './features/squad-planner/components/SavedSquadRosterPicker';
import SquadReportActions from './features/squad-planner/components/SquadReportActions';
import { useSquadPlannerModel } from './features/squad-planner/hooks/useSquadPlannerModel';
import './i18n/register-workbench-i18n';
import './i18n/register-save-db-i18n';
import './squad-workspace.css';


const StaffBriefing = lazy(() => import('./features/squad-planner/components/StaffBriefing'));
const MatchdayWorkspace = lazy(() => import('./features/matchday/MatchdayWorkspace'));
const SetPiecePlanner = lazy(() => import('./features/squad-planner/components/SetPiecePlanner'));
const ClubPlanningPanel = lazy(() => import('./features/club-planning/ClubPlanningPanel'));
const TacticalLab = lazy(() => import('./features/squad-planner/components/TacticalLab'));
const PinEditor = lazy(() => import('./features/squad-planner/components/PinEditor'));
const ScenarioComparison = lazy(() => import('./features/squad-planner/components/ScenarioComparison'));
const PositionCoverageTable = lazy(() => import('./features/squad-planner/components/PositionCoverageTable'));

const SQUAD_SECTIONS = [
  { id: 'lineup', label: 'Starting eleven' },
  { id: 'constraints', label: 'Adjust squad' },
  { id: 'tactics', label: 'Tactical Lab' },
  { id: 'compare', label: 'Plan comparison' },
  { id: 'coverage', label: 'Position coverage and blockers' },
  { id: 'planning', label: 'Club planning' },
  { id: 'set-pieces', label: 'Set pieces' },
  { id: 'matchday', label: 'Matchday Manager' },
  { id: 'briefing', label: 'Staff briefing' }
] as const;
type SquadSection = typeof SQUAD_SECTIONS[number]['id'];

function SquadWorkspaceView({
  dataset,
  onImport,
  onOpenSaves,
  onDataset,
  plans,
  setPlans,
  active,
  setActive,
  tacticalScenarios,
  setTacticalScenarios,
  activeDecodedSave = null,
  clubFilterUid = null,
  onClubFilterChange,
  onOpenPlayer
}: {
  dataset: PlayerDataset | null;
  onImport: () => void;
  onOpenSaves?: () => void;
  onDataset: OpenPlayerDataset;
  plans: SquadPlans;
  setPlans: Dispatch<SetStateAction<SquadPlans>>;
  active: SquadPlanKey;
  setActive: Dispatch<SetStateAction<SquadPlanKey>>;
  tacticalScenarios: TacticalScenarios;
  setTacticalScenarios: Dispatch<SetStateAction<TacticalScenarios>>;
  activeDecodedSave?: DecodedSaveDatabase | null;
  clubFilterUid?: number | null;
  onClubFilterChange?: (clubUid: number | null) => void;
  onOpenPlayer?: (uid: number) => void;
}) {
  const { t } = useTranslation();
  const clubSelectId = useId();
  const sectionId = useId();
  const { section, visited, changeSection } = useVisitedTabs<SquadSection>('lineup');
  const {
    plan, solution, solutions, unknownPositions,
    changeFormation, onPin, onExclude, reset, onCopyPlanAtoB
  } = useSquadPlannerModel({ dataset, plans, setPlans, active, setActive });

  const clubsWithPlayers = useMemo(() => {
    if (!activeDecodedSave) return [];
    return activeDecodedSave.clubs
      .filter(club => club.playerCount > 0)
      .sort((a, b) => b.playerCount - a.playerCount || a.fullName.localeCompare(b.fullName));
  }, [activeDecodedSave]);

  const lineupContextKey = `${dataset?.saveId ?? dataset?.fileName}:${dataset?.importedAt}:${dataset?.clubFilterUid}:${active}:${plan.formation}:${solution?.lineup.map(slot => slot.playerId).join(',')}`;
  const isDecodedSource = dataset?.source === 'decoded_save' && activeDecodedSave !== null;

  return <div className="view-flow">
    <div className="page-title">
      <span className="mh-eyebrow">{t("SQUAD MANAGEMENT / CONSTRAINT-BASED ANALYSIS")}</span>
      <h1>{t("Squad Planner")}</h1>
      <p>{t("Pick a formation, keep your favorite players in position, exclude others and compare two possible starting elevens.")}</p>
    </div>
    {!dataset ? <>
      <SavedSquadRosterPicker onDataset={onDataset}/>
      <SquadEmptyState onImport={onImport} onOpenSaves={onOpenSaves}/>
    </> : <>
      {isDecodedSource && activeDecodedSave && onClubFilterChange && (
        <Surface className="squad-decoded-bar">
          <div className="squad-decoded-bar__meta">
            <Status tone="positive">{t('Decoded save active')}</Status>
            <strong>{activeDecodedSave.source.fileName}</strong>
            <span>
              {activeDecodedSave.source.edition} {activeDecodedSave.source.build}
              {activeDecodedSave.source.gameDate ? ` · ${activeDecodedSave.source.gameDate}` : ''}
            </span>
          </div>
          <label className="squad-decoded-bar__select" htmlFor={clubSelectId}>
            <span>{t('Active squad club')}</span>
            <select
              id={clubSelectId}
              aria-label={t('Select club squad from save')}
              value={clubFilterUid === null ? 'all' : String(clubFilterUid)}
              onChange={event => {
                const value = event.currentTarget.value;
                onClubFilterChange(value === 'all' ? null : Number(value));
              }}
            >
              <option value="all">{t('All players in save')} ({activeDecodedSave.counts.players.toLocaleString()})</option>
              {clubsWithPlayers.map(club => (
                <option key={club.uid} value={String(club.uid)}>
                  {club.shortName || club.fullName} ({club.playerCount})
                </option>
              ))}
            </select>
          </label>
        </Surface>
      )}
      <SquadScenarioHeader active={active} onSetActive={setActive} onCopyPlanAtoB={onCopyPlanAtoB}/>
      <SquadPlanLibraryControls key={dataset.importedAt + ':' + dataset.fileName}
        dataset={dataset} plans={plans} active={active}
        onRestore={(nextPlans, nextActive) => { setPlans(nextPlans); setActive(nextActive); }}/>
      {solutions && <SquadReportActions dataset={dataset} solutions={solutions}/>}
      <SquadControlBar formation={plan.formation} sourceName={dataset.fileName} playerCount={dataset.players.length} solution={solution} onChangeFormation={changeFormation}/>
      <SquadSummaryCards solution={solution} plan={plan} unknownPositions={unknownPositions}/>

      <SectionTabs<SquadSection> id={sectionId} label={t('Squad planner sections')}
        items={SQUAD_SECTIONS.map(item => ({ ...item, label: t(item.label) }))}
        active={section} onChange={changeSection}/>
      <div className="squad-section-panel" role="tabpanel" id={sectionId + '-panel'}
        aria-labelledby={sectionId + '-tab-' + section}>
        <Suspense fallback={<p role="status">{t('Loading…')}</p>}>
          {section === 'lineup' && solution && <div className="squad-workspace-grid">
            <TacticalPitch solution={solution}/>
            <LineupResults solution={solution}/>
          </div>}
          {section === 'constraints' && <>
            <SectionHeading eyebrow={t('WHAT-IF PLANNING')} title={t('Adjust Plan') + ' ' + active}/>
            {solution && !solution.complete && <div className="coverage-note" role="status">
              <Icon name="warning" size={16}/><SquadIssue reason={solution.reason}/>
            </div>}
            <PinEditor key={active + plan.formation} slots={FORMATIONS[plan.formation]} dataset={dataset}
              locks={plan.lockedSlots} excluded={plan.excludedPlayerIds}
              onPin={onPin} onExclude={onExclude} onClear={reset}/>
          </>}
          {/* Keep the visited tactical editor mounted to preserve its local adjustment history. */}
          {visited.has('tactics') && <div hidden={section !== 'tactics'}>
            <TacticalLab dataset={dataset} plans={plans} active={active} solution={solution}
              scenarios={tacticalScenarios} setScenarios={setTacticalScenarios}/>
          </div>}
          {section === 'compare' && solutions && <ScenarioComparison left={solutions.A} right={solutions.B}/>}
          {section === 'coverage' && <PositionCoverageTable solution={solution}/>}
          {section === 'briefing' && <StaffBriefing dataset={dataset} plan={plan} active={active} solution={solution}
            scenario={tacticalScenarios[active]} database={isDecodedSource ? activeDecodedSave : null} onNavigate={changeSection}/>}
          {visited.has('matchday') && <div hidden={section !== 'matchday'}>
            <MatchdayWorkspace key={lineupContextKey} dataset={dataset} plan={plan} active={active} solution={solution} database={isDecodedSource ? activeDecodedSave : null} onOpenPlayer={onOpenPlayer}/>
          </div>}
          {visited.has('set-pieces') && <div hidden={section !== 'set-pieces'}><SetPiecePlanner key={lineupContextKey} roster={dataset.players} solution={solution}/></div>}
          {visited.has('planning') && <div hidden={section !== 'planning'}><ClubPlanningPanel key={(activeDecodedSave?.source.saveId ?? '') + ':' + clubFilterUid}
            database={isDecodedSource ? activeDecodedSave : null} clubUid={clubFilterUid} dataset={dataset} plan={plan} active={active} solution={solution} onOpenPlayer={onOpenPlayer}/></div>}
        </Suspense>
      </div>

      <div className="coverage-note"><Icon name="shield" size={17}/>
        <p><strong>{t("Interpretation:")}</strong> {t("Plans A and B stay available while you browse this session. Role-fit estimates don't include match fitness, chemistry or hidden CA and PA.")}</p>
      </div>
    </>}
  </div>;
}


export const SquadWorkspace = memo(SquadWorkspaceView);
