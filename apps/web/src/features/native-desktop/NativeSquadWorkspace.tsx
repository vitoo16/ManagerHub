import { lazy, Suspense, useEffect, useId, useMemo, useState, type Dispatch, type SetStateAction } from 'react';
import { useTranslation } from 'react-i18next';
import { type SquadPlanKey, type SquadPlans, type TacticalScenarios } from '@managerhub/domain';
import { Button, Icon, SectionTabs, Surface } from '@managerhub/ui';
import type { TacticalAdjustmentHistory } from '@managerhub/domain/tactical-state';
import type { NativeSourceSelection } from './native-contract';
import { nativeSelection, nativeSelectionError } from './native-transport';
import type { NativeSquad } from './native-squad-contract';
import { useVisitedTabs } from '../useVisitedTabs';
import { useSquadPlanActions } from '../squad-planner/hooks/useSquadPlanActions';
import TacticalPitch from '../squad-planner/components/TacticalPitch';
import LineupResults from '../squad-planner/components/LineupResults';
import SquadScenarioHeader from '../squad-planner/components/SquadScenarioHeader';
import SquadSummaryCards from '../squad-planner/components/SquadSummaryCards';
import SquadControlBar from '../squad-planner/components/SquadControlBar';
import SquadPlanLibraryControls from '../squad-planner/components/SquadPlanLibraryControls';
import SquadReportActions from '../squad-planner/components/SquadReportActions';
import '../../i18n/register-workbench-i18n';
import '../../squad-workspace.css';

const StaffBriefing = lazy(() => import('../squad-planner/components/StaffBriefing'));
const SetPiecePlanner = lazy(() => import('../squad-planner/components/SetPiecePlanner'));
const MatchdayWorkspace = lazy(() => import('../matchday/MatchdayWorkspace'));
const ClubPlanningPanel = lazy(() => import('../club-planning/ClubPlanningPanel'));
const TacticalLab = lazy(() => import('../squad-planner/components/TacticalLab'));
const NativeSquadConstraints = lazy(() => import('./NativeSquadConstraints'));
const PositionCoverageTable = lazy(() => import('../squad-planner/components/PositionCoverageTable'));
const ScenarioComparison = lazy(() => import('../squad-planner/components/ScenarioComparison'));
const SECTIONS = [
  {id:'lineup',label:'Starting eleven'}, {id:'constraints',label:'Adjust squad'},
  {id:'tactics',label:'Tactical Lab'}, {id:'compare',label:'Plan comparison'}, {id:'coverage',label:'Position coverage and blockers'}, {id:'set-pieces',label:'Set pieces'}, {id:'planning',label:'Club planning'}, {id:'matchday',label:'Matchday Manager'}, {id:'briefing',label:'Staff briefing'}
] as const;
type Section = typeof SECTIONS[number]['id'];

type Props = {
  onOpenPlayer:(uid:number)=>void;
  selected: NativeSourceSelection;
  plans: SquadPlans;
  active: SquadPlanKey;
  setPlans: Dispatch<SetStateAction<SquadPlans>>;
  setActive: Dispatch<SetStateAction<SquadPlanKey>>;
  scenarios:TacticalScenarios;
  setScenarios:Dispatch<SetStateAction<TacticalScenarios>>;
  history:TacticalAdjustmentHistory;
  setHistory:Dispatch<SetStateAction<TacticalAdjustmentHistory>>;
};
type Result = {id:string;plans:SquadPlans;data?:NativeSquad;error?:string};

export default function NativeSquadWorkspace({selected,plans,active,setPlans,setActive,scenarios,setScenarios,history,setHistory,onOpenPlayer}: Props) {
  const {t} = useTranslation();
  const sectionId = useId();
  const {section,visited,changeSection} = useVisitedTabs<Section>('lineup');
  const [result,setResult] = useState<Result | null>(null);
  const [retry,setRetry] = useState(0);
  const {changeFormation,onPin,onExclude,reset,onCopyPlanAtoB} = useSquadPlanActions({setPlans,active,setActive});
  // Debounce revisions/plan edits; serialize inside Rust. Never display a result
  // for previous constraints or source revision, even while the next query is pending.
  useEffect(() => {
    let disposed = false;
    let timer: ReturnType<typeof setTimeout>;
    const compute = async (attempt: number) => {
      try {
        const data = await nativeSelection.squad(selected,plans);
        if (!disposed) setResult({id:selected.id,plans,data});
      } catch (err) {
        if (disposed) return;
        if (err === 'busy' && attempt < 8) timer = setTimeout(() => void compute(attempt+1),150);
        else setResult({id:selected.id,plans,error:nativeSelectionError(err)});
      }
    };
    timer = setTimeout(() => void compute(0),100);
    return () => { disposed=true; clearTimeout(timer); };
  },[selected,plans,retry]);
  const current = result?.id === selected.id && result.plans === plans ? result : null;
  const data = current?.data;
  const plan = plans[active];
  const solution = data?.solutions[active] ?? null;
  const pending = current === null;
  const lineupKey = [selected.id,active,plan.formation,...(solution?.lineup.map(item=>item.playerId)??[])].join(':');
  const reportSource = useMemo(() => ({
    fileName:selected.source.fileName, source:'decoded_save' as const,
    actualCaAvailable:false, potentialAbilityAvailable:false, saveId:selected.source.sha256,
    saveEdition:'FM2013', saveBuild:selected.source.summary?.gameVersion, saveMode:selected.context.mode
  }),[selected]);
  const scopeName = selected.context.managedClub?.name || t('All clubs');

  return <div className="view-flow native-squad-workspace">
    <div className="page-title">
      <span className="mh-eyebrow">{t('SQUAD MANAGEMENT / CONSTRAINT-BASED ANALYSIS')}</span>
      <h1>{t('Squad Planner')}</h1>
      <p>{t('Pick a formation, keep your favorite players in position, exclude others and compare two possible starting elevens.')}</p>
    </div>
    <Surface className="native-squad-context">
      <Icon name="shield" size={18}/>
      <div><strong>{scopeName}</strong><small>{t('Shared native session · Planning only')} · {t(selected.context.mode==='editor'?'Editor mode':'Realism mode')}</small></div>
      <span>{(selected.context.managedClub?.playerCount ?? selected.source.database.counts.players).toLocaleString()} {t('players')}</span>
    </Surface>
    <SquadScenarioHeader active={active} onSetActive={setActive} onCopyPlanAtoB={onCopyPlanAtoB}/>
    <SquadPlanLibraryControls key={selected.id} native={selected} plans={plans} active={active} disabled={pending}
      onRestore={(nextPlans,nextActive)=>{setPlans(nextPlans);setActive(nextActive);}}/>
    <SquadControlBar formation={plan.formation} sourceName={selected.source.fileName}
      playerCount={selected.context.managedClub?.playerCount ?? selected.source.database.counts.players}
      solution={solution} onChangeFormation={changeFormation} native busy={pending}/>
    <SquadSummaryCards solution={solution} plan={plan} unknownPositions={data?.unknownPositions ?? null}/>
    <SectionTabs<Section> id={sectionId} label={t('Squad planner sections')}
      items={SECTIONS.map(item=>({...item,label:t(item.label)}))} active={section} onChange={changeSection}/>
    <div role="tabpanel" id={sectionId+'-panel'} aria-labelledby={sectionId+'-tab-'+section} className="squad-section-panel" aria-busy={pending}>
      {pending && <Surface className="native-squad-message"><p role="status">{t('Calculating native starting elevens…')}</p></Surface>}
      {current?.error && <Surface className="native-squad-message"><p role="alert">{t(current.error)}</p>
        <Button onClick={()=>{setResult(null);setRetry(value=>value+1);}}>{t('Retry')}</Button></Surface>}
      <Suspense fallback={<p role="status">{t('Loading…')}</p>}>
        {section==='lineup' && solution && <div className="squad-workspace-grid"><TacticalPitch solution={solution}/><LineupResults solution={solution}/></div>}
        {section==='constraints' && <NativeSquadConstraints selected={selected} plan={plan} solution={solution}
          busy={pending} onPin={onPin} onExclude={onExclude} onClear={reset}/>}
        {section==='tactics' && <TacticalLab native={selected} plans={plans} active={active} solution={solution}
          scenarios={scenarios} setScenarios={setScenarios} history={history} setHistory={setHistory}/>}
        {visited.has('set-pieces') && <div hidden={section!=='set-pieces'}>
          <SetPiecePlanner key={lineupKey} native={selected} visible={section==='set-pieces'} solution={solution}/>
        </div>}
        {visited.has('planning') && <div hidden={section!=='planning'}>
          <ClubPlanningPanel key={selected.sessionId+':'+(selected.context.managedClub?.uid??'all')}
            native={selected} plan={plan} active={active} solution={solution} onOpenPlayer={onOpenPlayer} visible={section==='planning'}/>
        </div>}
        {visited.has('matchday') && <div hidden={section!=='matchday'}>
          <MatchdayWorkspace key={lineupKey} native={selected} visible={section==='matchday'} plan={plan} active={active} solution={solution} onOpenPlayer={onOpenPlayer}/>
        </div>}
        {section==='briefing' && <StaffBriefing native={selected} plan={plan} active={active} solution={solution}
          scenario={scenarios[active]} onNavigate={changeSection}/>}
        {section==='compare'  && data && <ScenarioComparison left={data.solutions.A} right={data.solutions.B} comparison={data.comparison}/>}
        {section==='coverage' && solution && <PositionCoverageTable solution={solution}/>}
      </Suspense>
    </div>
    {data && <SquadReportActions dataset={reportSource} solutions={data.solutions}/>}
    <div className="coverage-note"><Icon name="shield" size={17}/><p>{t("Plans A and B stay available while you browse this session. Role-fit estimates don't include match fitness, chemistry or hidden CA and PA.")}</p></div>
    <p className="module-disclaimer">{t('Saved squad plans and tactical scenarios use native device storage. Reports use native file selection.')}</p>
  </div>;
}
