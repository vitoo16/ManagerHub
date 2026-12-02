import { memo, useEffect, useId, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { ATTRIBUTE_LABELS, createDevelopmentReportCsvFromResults, evaluateDevelopmentScenario, getEditionRoles, type AttributeKey,
  type AbilityVisibility, type DevelopmentScenario, type PlayerExport } from '@managerhub/domain';
import { AttributeInput, AttributeValue, Button, Surface } from '@managerhub/ui';
import { DEFAULT_ROLE_TARGET, ROLE_DUTY_LABELS, RoleTargetSelector } from './RoleTargetSelector';
import { AbilityBudgetFields, RcaModelDisclosure } from './AbilityBudgetFields';
import { AbilityBudgetView } from './AbilityBudgetView';
import type { NativeAbilitySnapshot } from './native-desktop/native-ability-contract';
import type { DevelopmentBackend, DevelopmentResults } from './development-view-model';
import { ReportPagination, reportPage } from './ReportPagination';
import { DevelopmentScenarioLibrary } from './DevelopmentScenarioLibrary';
import { DevelopmentPriorityPreview } from './DevelopmentPriorityPreview';
import { useReportExport } from '../useReportExport';
import '../i18n/register-workbench-i18n';
import './editor-form.css';


const emptyScenario = (): DevelopmentScenario => ({ target: DEFAULT_ROLE_TARGET, benchmark: 16, overrides: {}, locked: [] });
type Props = { readonly player: PlayerExport; readonly edition: string | null; readonly build: string | null; readonly sourceId: string; readonly visibility: AbilityVisibility; readonly backend?: DevelopmentBackend; readonly nativeBudget?: NativeAbilitySnapshot };

function DevelopmentWorkbench({ player, edition, build, sourceId, visibility, backend, nativeBudget }: Props) {
  const { t } = useTranslation();
  const {exporting, exportError, exportNotice, exportReport} = useReportExport('Could not create this report. Your development scenarios are unchanged.', `${sourceId}:${visibility}:${player.id}`);
  const benchmarkId = useId();
  const [active, setActive] = useState<'A' | 'B'>('A');
  const [scenarios, setScenarios] = useState(() => ({ A: emptyScenario(), B: emptyScenario() }));
  const [page, setPage] = useState(0);
  const [libraryOpen, setLibraryOpen] = useState(false);
  const scenario = scenarios[active];
  const browserResults = useMemo(() => backend ? null : ({
    A: evaluateDevelopmentScenario(player, edition, build, scenarios.A, visibility),
    B: evaluateDevelopmentScenario(player, edition, build, scenarios.B, visibility)
  }), [backend, player, edition, build, scenarios, visibility]);
  const [native, setNative] = useState<{ scenarios: typeof scenarios; results: DevelopmentResults | null; error: boolean } | null>(null);
  const [retry, setRetry] = useState(0);
  useEffect(() => {
    if (!backend) return;
    let current = true;
    void backend.evaluate(scenarios).then(results => {
      if (current) setNative({ scenarios, results, error: false });
    }).catch(() => { if (current) setNative({ scenarios, results: null, error: true }); });
    return () => { current = false; };
  }, [backend, scenarios, retry]);
  const nativeCurrent = native?.scenarios === scenarios ? native : null;
  const results: DevelopmentResults = browserResults ?? nativeCurrent?.results ?? { A: null, B: null };
  const result = results[active];
  const loading = !!backend && !nativeCurrent;
  const error = !!backend && !!nativeCurrent?.error;
  const prior = backend && native?.results && native.scenarios[active].target === scenario.target && native.scenarios[active].benchmark === scenario.benchmark ? native.results[active] : null;
  const tableResult = result ?? prior;
  const range = reportPage(tableResult?.rows.length ?? 0, page, 8);
  const update = (next: DevelopmentScenario) => setScenarios(current => ({ ...current, [active]: next }));
  const edit = (key: AttributeKey, raw: string, current: number) => {
    if (!/^\d+$/u.test(raw)) return;
    const value = Number(raw);
    if (!Number.isInteger(value) || value < current || value > 20) return;
    const overrides = { ...scenario.overrides };
    if (value === current) delete overrides[key];
    else overrides[key] = value;
    update({ ...scenario, overrides });
  };
  const toggleLock = (key: AttributeKey) => {
    const locked = scenario.locked.includes(key);
    const overrides = { ...scenario.overrides };
    if (!locked) delete overrides[key];
    update({ ...scenario, overrides, locked: locked ? scenario.locked.filter(item => item !== key) : [...scenario.locked, key] });
  };
  const score = (value: number | null | undefined) => value == null ? '—' : value + '/100';
  return <Surface className="scout-panel development-panel">
    <header className="development-heading"><div><span className="development-eyebrow">{t('Development')}</span><h3>{t('Role-based development')}</h3></div>
      <span className="development-model-tag">{t('Hypothetical scenario')}</span></header>
    <p className="module-disclaimer">{t(visibility === 'editor' ? 'Manual what-if profiles only. These are not predicted future attributes or profiles proven feasible at a target CA. They never modify your draft or save.' : 'Manual what-if profiles only. These are not predicted future attributes. They never modify your draft or save.')}</p>
    {edition !== null && edition !== 'FM2013' ? <p role="status">{t('This edition has no development role reference.')}</p> : <>
      {backend ? visibility === 'editor' && nativeBudget && <details className="development-library-details"><summary>{t('Ability & Reputation')}</summary>
        <AbilityBudgetView budget={nativeBudget} ca={nativeBudget.ca} pa={nativeBudget.pa} editor={false} draftCa={player.draftCa} draftPa={player.draftPa}/>
      </details> : <AbilityBudgetFields visibility={visibility} edition={edition} build={build} ca={player.actualCa} pa={player.potentialAbility}
        playerContext={player}/>}
      <div className="save-db-actions" role="group" aria-label={t('Development scenario')}>
        {(['A','B'] as const).map(id => <Button key={id} type="button" aria-pressed={active === id}
          variant={active === id ? 'primary' : 'default'} onClick={() => { setActive(id); setPage(0); }}>{t('Scenario')} {id}</Button>)}
        <Button type="button" onClick={() => { update(emptyScenario()); setPage(0); }}>{t('Reset scenario')}</Button>
      </div>
      <details className="development-library-details" onToggle={event => setLibraryOpen(event.currentTarget.open)}>
        <summary>{t('Saved development scenarios')}</summary>
        {libraryOpen && <DevelopmentScenarioLibrary player={player} edition={edition} build={build} sourceId={sourceId} scenario={scenario} active={active} nativeStorage={backend?.library}
          onRestore={next => { update(next); setPage(0); }}/>}
      </details>
      <div className="development-target"><RoleTargetSelector target={scenario.target} allowAutomatic={false} onChange={target => {
        update({ ...scenario, target, overrides: {}, locked: [] }); setPage(0);
      }}/>
      <div className="player-attribute-controls">
        <div className="player-attribute-field"><label htmlFor={benchmarkId}>{t('Reference attribute level')}</label>
          <select id={benchmarkId} value={scenario.benchmark} onChange={event => { update({ ...scenario, benchmark: Number(event.currentTarget.value) }); setPage(0); }}>
            {Array.from({ length: 20 }, (_, index) => index + 1).map(value => <option key={value}>{value}</option>)}
          </select>
        </div>
      </div>
      </div>
      <p className="module-disclaimer">{t('Priority is role importance × remaining gap to your reference level. Edit observed values explicitly or lock them; missing values remain unknown. Changing role resets that scenario’s attribute assumptions.')}</p>
      {loading && <p role="status">{t('Calculating development scenario…')}</p>}
      {error && <p role="alert">{t('Development calculation unavailable.')} <Button variant="quiet" onClick={() => {setNative(null); setRetry(value => value+1);}}>{t('Retry')}</Button></p>}
      {result && <>
        <div className="development-metrics">
          <div><span>{t('Role fit before / after')}</span><strong>{score(result.before.score)} <span className="development-arrow">→</span> {score(result.after.score)}</strong></div>
          <div><span>{t('Position familiarity')}</span><strong>{result.familiarity == null ? '—' : result.familiarity + '/20'}</strong></div>
          <div><span>{t('Attribute coverage')}</span><strong>{Math.round(result.before.coverage * 100)}%</strong></div>
        </div>
        <DevelopmentPriorityPreview key={active + JSON.stringify(scenario)} player={player} edition={edition} build={build}
          scenario={scenario} prioritize={backend?.prioritize} onApply={next => { update(next); setPage(0); }}/>
        {visibility === 'editor' && result.rcaBefore && <RcaModelDisclosure report={result.rcaBefore} target/>}
        {visibility === 'editor' && result.advisoryRcaBefore !== null && result.advisoryRcaAfter !== null && (
          <div className="insight-line">
            <span>{t('Advisory RCA before / after')}</span>
            <strong>{result.advisoryRcaBefore} → {result.advisoryRcaAfter} ({result.advisoryRcaDelta !== null && result.advisoryRcaDelta > 0 ? `+${result.advisoryRcaDelta}` : String(result.advisoryRcaDelta ?? '—')})</strong>
          </div>
        )}
        {visibility === 'editor' && result.advisoryExceedsPa && (
          <p className="module-disclaimer" role="status">{t('Scenario Advisory RCA exceeds Potential Ability (PA).')}</p>
        )}
      </>}
      {tableResult && <>
        <div className="editor-diff-wrap" role="region" aria-label={t('Development attribute assumptions')} tabIndex={0}><table className="compare-table development-table" aria-busy={loading} aria-label={t('Development attribute assumptions')}>
          <thead><tr><th scope="col">{t('Attributes')}</th><th scope="col">{t('Current')}</th><th scope="col">{t('Proposed')}</th><th scope="col">{t('Change')}</th>{visibility === 'editor' && <th scope="col">{t('RCA weight')}</th>}<th scope="col">{t('Priority')}</th><th scope="col">{t('Lock')}</th></tr></thead>
          <tbody>{tableResult.rows.slice(range.start, range.end).map(row => <tr key={row.key}>
            <th scope="row">{t(ATTRIBUTE_LABELS[row.key])}</th><td><AttributeValue value={row.current}/></td>
            <td><AttributeInput aria-label={t('Proposed') + ' ' + t(ATTRIBUTE_LABELS[row.key])} min={row.current ?? 1} max={20}
              value={scenario.overrides[row.key] ?? row.current} disabled={row.current === null || scenario.locked.includes(row.key)}
              onChange={event => { if (row.current !== null) edit(row.key, event.currentTarget.value, row.current); }}/></td>
            <td>{loading || error ? '—' : row.change == null ? '—' : row.change > 0 ? '+' + row.change : '0'}</td>
            {visibility === 'editor' && <td>{row.rcaWeight ?? '—'}</td>}
            <td>{loading || error ? '—' : row.priority ?? '—'}</td>
            <td><input type="checkbox" aria-label={t('Lock') + ' ' + t(ATTRIBUTE_LABELS[row.key])} checked={scenario.locked.includes(row.key)}
              disabled={row.current === null} onChange={() => toggleLock(row.key)}/></td>
          </tr>)}</tbody>
        </table></div>
        <ReportPagination label={t('Development attributes page')} range={range} onChange={setPage}/>
      </>}
      <h3>{t('Compare development paths')}</h3>
      <div className="save-db-actions">
        <Button type="button" disabled={exporting || !results.A || !results.B || !!results.A.rejected.length || !!results.B.rejected.length}
          onClick={() => void exportReport(() => createDevelopmentReportCsvFromResults(player, sourceId, edition, build, scenarios, visibility, results), 'managerhub-development-report.csv')}>{t('Export development report')}</Button>
      </div>
      {exportError && <p role="alert">{t(exportError)}</p>}
      {exportNotice && <p role="status">{t(exportNotice)}</p>}
      <div className="development-comparison" role="region" aria-label={t('Development scenario comparison')} tabIndex={0}><table className="compare-table" aria-label={t('Development scenario comparison')}>
        <thead><tr><th scope="col">{t('Scenario')}</th><th scope="col">{t('Target role')}</th><th scope="col">{t('Role fit before / after')}</th>{visibility === 'editor' && <th scope="col">{t('Advisory RCA Δ')}</th>}<th scope="col">{t('Changed attributes')}</th></tr></thead>
        <tbody>{(['A','B'] as const).map(id => {
          const roleTitle = getEditionRoles('FM2013').find(role => role.id === scenarios[id].target.roleId)?.nativeTitle;
          return <tr key={id}>
          <th scope="row">{id}</th><td>{roleTitle ? t(roleTitle) : '—'} · {scenarios[id].target.position} · {t(ROLE_DUTY_LABELS[scenarios[id].target.duty])}</td>
          <td>{score(results[id]?.before.score)} → {score(results[id]?.after.score)}</td>
          {visibility === 'editor' && <td>{results[id]?.advisoryRcaDelta == null ? '—' : results[id]!.advisoryRcaDelta! > 0 ? `+${results[id]!.advisoryRcaDelta}` : String(results[id]!.advisoryRcaDelta)}</td>}
          <td>{results[id]?.changes ?? '—'}</td>
        </tr>;
        })}</tbody>
      </table></div>
      <p className="module-disclaimer">{t(visibility === 'editor' ? 'The scenarios may use different roles and attribute assumptions. Their scores do not prove equal CA cost. Scenarios reset when the source player changes or you leave this panel.' : 'The scenarios may use different roles and attribute assumptions. Scenarios reset when the source player changes or you leave this panel.')}</p>
    </>}
  </Surface>;
}

function PlayerDevelopmentPanel(props: Props) {
  const { player, edition, build, sourceId, visibility } = props;
  // Exact relevant source values bound to the local scenario; never retain stale assumptions.
  const revision = JSON.stringify([visibility, sourceId, player.id, edition, build, player.actualCa, player.potentialAbility,
    player.age, player.attributes, player.positions, player.leftFoot, player.rightFoot]);
  return <DevelopmentWorkbench key={revision} {...props}/>;
}
export default memo(PlayerDevelopmentPanel);
