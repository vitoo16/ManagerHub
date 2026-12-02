import { useMemo } from 'react';
import { useTranslation } from 'react-i18next';
import {buildStaffBriefing,createStaffBriefingCsv,staffBriefingFilename} from '@managerhub/domain/staff-briefing';
import type {PlayerDataset} from '@managerhub/domain/player-import';
import type {SquadPlanConfig,SquadPlanKey} from '@managerhub/domain/squad-scenarios';
import type {SquadSolution} from '@managerhub/domain/squad-optimizer';
import {tacticalScenarioForFormation,type TacticalScenario} from '@managerhub/domain/tactical-scenarios';
import type {NativeSourceSelection} from '../../native-desktop/native-contract';
import {useNativeMatchday} from '../../native-desktop/useNativeMatchday';
import NativeScoutStatus from '../../native-desktop/NativeScoutStatus';
import type { DecodedSaveDatabase } from '@managerhub/domain/fm2013-offline';
import { Button, Surface } from '@managerhub/ui';
import { useReportExport } from '../../../useReportExport';
import { formatPounds } from '../../club-planning/club-planning-format';
import { registerTranslationBundle } from '../../../i18n';
import briefingVi from '../../../i18n/staff-briefing-vi';
import '../../../i18n/register-club-planning-i18n';
import '../../save-session/save-session.css';
import '../../club-planning/club-planning.css';
import './staff-briefing.css';

registerTranslationBundle(briefingVi);
const DESTINATIONS = { assistant: 'tactics', scout: 'coverage', development: 'planning', director: 'planning' } as const;
type Destination = typeof DESTINATIONS[keyof typeof DESTINATIONS];

type Props = {
  readonly plan: SquadPlanConfig;
  readonly active: SquadPlanKey;
  readonly solution: SquadSolution | null;
  readonly scenario: TacticalScenario;
  readonly onNavigate: (section: Destination) => void;
} & ({ readonly dataset: PlayerDataset; readonly database: DecodedSaveDatabase | null } |
  { readonly native: NativeSourceSelection });

export default function StaffBriefing(props: Props) {
  const {plan,active,solution,scenario,onNavigate}=props;
  const native='native' in props?props.native:undefined;
  const dataset='dataset' in props?props.dataset:null;
  const database='database' in props?props.database:null;
  const {t}=useTranslation();
  const {exporting, exportError, exportNotice, exportReport} = useReportExport('Could not create this report. Your squad plans are unchanged.', native?.id ?? dataset);
  const web=useMemo(()=>dataset?buildStaffBriefing(dataset,plan,active,solution,scenario,database):null,
    [dataset,plan,active,solution,scenario,database]);
  const remote=useNativeMatchday<'briefing'>(native,native?.context.managedClub&&solution?
    {request:{kind:'briefing',plan,active,scenario:tacticalScenarioForFormation(scenario,plan.formation)},baseline:solution}:null);
  const report=native?remote.data:web;
  if(!report){
    if(native?.context.managedClub){
      return <Surface className="editor-section staff-briefing-panel">
        <NativeScoutStatus {...remote} loading={!solution||remote.loading} message="Calculating native staff briefing…"/>
      </Surface>;
    }
    return <Surface><p role="status">{t('Select one club in the active save for a staff briefing.')}</p></Surface>;
  }
  return <Surface className="editor-section club-planning-panel staff-briefing-panel">
    <h3>{t('Staff briefing')}</h3>
    <p className="module-disclaimer">{t('Offline, deterministic staff perspectives from the current roster and plan. No external AI, native writes or predicted results.')}</p>
    <p>{report.clubName ?? report.fileName} · {report.edition ?? t('Player export')} {report.build ?? ''} · {report.gameDate ?? '—'} · {t('Plan')} {active} · {report.formation}</p>
    <div className="staff-briefing-grid">{report.sections.map(section => <section key={section.id} className="editor-section staff-briefing-perspective" aria-label={t(section.title)}>
      <h4>{t(section.title)}</h4>
      <dl className="editor-profile-grid">{section.metrics.map(metric => <div key={metric.label}><dt>{t(metric.label)}</dt>
        <dd>{metric.unit === 'GBP/week' ? formatPounds(typeof metric.value === 'number' ? metric.value : null) : metric.value ?? '—'}</dd></div>)}</dl>
      <p className="module-disclaimer">{t(section.limitation)}</p>
      {(section.id === 'assistant' || section.id === 'scout' || report.clubName !== null) &&
        <Button variant="quiet" type="button" aria-label={`${t('Review supporting analysis')} · ${t(section.title)}`} onClick={() => onNavigate(DESTINATIONS[section.id])}>{t('Review supporting analysis')}</Button>}
    </section>)}</div>
    <Button variant="quiet" type="button" disabled={exporting} onClick={() => void exportReport(() => createStaffBriefingCsv(report), staffBriefingFilename(report.fileName))}>{t('Export staff briefing as CSV')}</Button>
    {exportError && <p role="alert">{t(exportError)}</p>}
    {exportNotice && <p role="status">{t(exportNotice)}</p>}
  </Surface>;
}
