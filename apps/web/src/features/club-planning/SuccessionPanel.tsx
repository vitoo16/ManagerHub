import { SavedWorkbenchControls } from '../SavedWorkbenchControls';
import type { GetFootballWorkbenchBinding } from '../useFootballWorkbenchBinding';
import { useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { buildClubContinuity, CONTINUITY_YEARS, type ContinuityYears, type PlayerDataset, type SquadPlanConfig, type SquadSolution } from '@managerhub/domain';
import { formatPounds, parsePlanningAmount } from './club-planning-format';
import SquadIssue from '../squad-planner/components/SquadIssue';
import type { NativeSourceSelection } from '../native-desktop/native-contract';
import { useNativeClubPlanning } from '../native-desktop/useNativeClubPlanning';
import NativeScoutStatus from '../native-desktop/NativeScoutStatus';

const ISSUE_LABELS = {
  'contract-ending': 'Contract ends by horizon', 'contract-unknown': 'Unknown contract expiry', 'loaned-in': 'Loan retention uncertain',
  'age-limit': 'Above age ceiling', 'age-unknown': 'Unknown future age', 'wage-limit': 'Above wage ceiling', 'wage-unknown': 'Unknown wage', 'excluded': 'Excluded from plan'
} as const;

type Props={readonly plan:SquadPlanConfig;readonly solution:SquadSolution|null}&
  ({readonly dataset:PlayerDataset;readonly binding:GetFootballWorkbenchBinding}|{readonly native:NativeSourceSelection;readonly binding?:GetFootballWorkbenchBinding;readonly visible:boolean});

export function SuccessionPanel(props:Props) {
  const {plan,solution}=props;
  const dataset='dataset' in props?props.dataset:undefined;
  const native='native' in props?props.native:undefined;
  const visible='visible' in props?props.visible:true;
  const { t } = useTranslation();
  const [years, setYears] = useState<ContinuityYears>(3);
  const [maxAge, setMaxAge] = useState(34);
  const [maximumWeeklyWage, setMaximumWeeklyWage] = useState('');
  const [minimumAverageFit, setMinimumAverageFit] = useState(60);
  const maximumWeeklyWageGbp = parsePlanningAmount(maximumWeeklyWage);
  const invalidWage = maximumWeeklyWage !== '' && (maximumWeeklyWageGbp === null || maximumWeeklyWageGbp > 10_000_000);
  const webReport = useMemo(() => invalidWage || !dataset ? null : buildClubContinuity(dataset.players, plan, solution, dataset.saveGameDate ?? null, {
    years, maxAge, maximumWeeklyWageGbp, minimumAverageFit
  }), [dataset?.players, dataset?.saveGameDate, plan, solution, years, maxAge, maximumWeeklyWageGbp, minimumAverageFit, invalidWage]);
  const remote=useNativeClubPlanning<'continuity'>(native,visible&&native?.context.managedClub&&solution?.complete&&!invalidWage
    ?{kind:'continuity',plan,criteria:{years,maxAge,maximumWeeklyWageGbp,minimumAverageFit}}:null);
  const report=webReport??remote.data;
  return <div className="editor-section">
    <h3>{t('Succession and club strategy')}</h3>
    <p className="module-disclaimer">{t('Set your own age and wage constraints and a role-fit goal. Retention requires a known contract beyond the horizon and known age. Current attributes are held constant; no growth, renewal, transfer or future cash is predicted.')}</p>
    <div className="editor-field-grid">
      <label className="editor-field"><span>{t('Planning horizon (years)')}</span><select value={years} onChange={event => setYears(Number(event.target.value) as ContinuityYears)}>
        {CONTINUITY_YEARS.map(value => <option key={value}>{value}</option>)}
      </select></label>
      <label className="editor-field"><span>{t('Maximum age at horizon')}</span><select value={maxAge} onChange={event => setMaxAge(Number(event.target.value))}>
        {Array.from({ length: 28 }, (_, i) => 18 + i).map(value => <option key={value}>{value}</option>)}
      </select></label>
      <label className="editor-field"><span>{t('Weekly wage ceiling per player (£)')}</span><input type="number" min={0} max={10_000_000} step={1}
        value={maximumWeeklyWage} placeholder={t('No wage ceiling')} aria-invalid={invalidWage || undefined} onChange={event => setMaximumWeeklyWage(event.target.value)}/></label>
      <label className="editor-field"><span>{t('Minimum average role-fit goal')}</span><select value={minimumAverageFit} onChange={event => setMinimumAverageFit(Number(event.target.value))}>
        {Array.from({ length: 21 }, (_, i) => i * 5).map(value => <option key={value}>{value}</option>)}
      </select></label>
    </div>
    {props.binding&&<SavedWorkbenchControls binding={props.binding} kind="continuity" value={{ years, maxAge, maximumWeeklyWageGbp, minimumAverageFit }}
      canSave={!invalidWage && report !== null} onRestore={value => { setYears(value.years); setMaxAge(value.maxAge);
        setMaximumWeeklyWage(value.maximumWeeklyWageGbp === null ? '' : String(value.maximumWeeklyWageGbp)); setMinimumAverageFit(value.minimumAverageFit); }}
      describe={value => t('Planning horizon (years)') + ': ' + value.years}/>}
    {invalidWage && <p role="alert">{t('Enter whole numbers within the displayed ranges.')}</p>}
    <NativeScoutStatus {...remote} message="Calculating native club planning…"/>
    {!invalidWage && !report && !remote.loading && !remote.error && <p role="status">{t('A complete starting eleven and known save date are required.')}</p>}
    {report && <>
      <dl className="editor-profile-grid" aria-label={t('Continuity summary')}>
        <div><dt>{t('Horizon date')}</dt><dd>{report.horizon}</dd></div>
        <div><dt>{t('Roster satisfying constraints')}</dt><dd>{report.retainedCount}/{report.rosterCount}</dd></div>
        <div><dt>{t('Starters requiring review')}</dt><dd>{report.atRisk}/11</dd></div>
        <div><dt>{t('Current XI weekly wage total')}</dt><dd>{formatPounds(report.currentWages.total)}</dd></div>
        <div><dt>{t('Continuity XI weekly wage total')}</dt><dd>{formatPounds(report.futureWages.total)}</dd></div>
        <div><dt>{t('Missing wages: current / continuity XI')}</dt><dd>{report.currentWages.missing ?? '—'} / {report.futureWages.missing ?? '—'}</dd></div>
        <div><dt>{t('Known weekly wage subtotal: current / continuity XI')}</dt><dd>{formatPounds(report.currentWages.known)} / {formatPounds(report.futureWages.known)}</dd></div>
        <div><dt>{t('Role-fit point difference')}</dt><dd>{report.comparison.roleFitDelta ?? '—'}</dd></div>
        <div><dt>{t('Role-fit goal')}</dt><dd>{report.fitGoalMet === null ? '—' : t(report.fitGoalMet ? 'Goal met' : 'Goal not met')}</dd></div>
      </dl>
      <p role="status">{t(report.future.complete ? 'Starting eleven ready' : 'Starting eleven incomplete')}</p>
      {!report.future.complete && <SquadIssue reason={report.future.reason}/>}
      {report.releasedPins.length > 0 && <p>{t('Ineligible current pins are released only in this continuity scenario.')}</p>}
      <div className="editor-diff-wrap" tabIndex={0} role="region" aria-label={t('Succession map')}><table className="compare-table succession-table" aria-label={t('Succession map')}>
        <thead><tr><th scope="col">{t('Position')}</th><th scope="col">{t('Incumbent')}</th><th scope="col">{t('Age at horizon')}</th><th scope="col">{t('Contract expiry')}</th>
          <th scope="col">{t('Review reasons')}</th><th scope="col">{t('Continuity assignment')}</th></tr></thead>
        <tbody>{report.rows.map(row => <tr key={row.assignment.slot.id}>
          <th scope="row">{row.assignment.slot.label}</th><td>{row.assignment.name}</td><td>{row.ageAtHorizon ?? '—'}</td><td>{row.expiry ?? '—'}</td>
          <td>{row.issues.length ? row.issues.map(issue => t(ISSUE_LABELS[issue])).join(' · ') : t('Within selected constraints')}</td>
          <td>{row.replacement ? `${row.replacement.name} · ${row.replacementAge ?? '—'} · ${row.replacement.roleScore}/100` : '—'}</td>
        </tr>)}</tbody>
      </table></div>
      <p className="module-disclaimer">{t('Wages refer only to the chosen eleven, not the club wage bill. An incomplete lineup does not establish that recruitment is required; missing evidence may be the cause.')}</p>
    </>}
  </div>;
}
