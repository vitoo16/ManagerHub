import { SavedWorkbenchControls } from '../SavedWorkbenchControls';
import type { GetFootballWorkbenchBinding } from '../useFootballWorkbenchBinding';
import { useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { buildMatchdayContingency, MAX_MATCHDAY_ABSENCES, type ContingencyStrategy, type PlayerExport, type SquadPlanConfig, type SquadSolution } from '@managerhub/domain';
import { Button } from '@managerhub/ui';
import type { NativeSourceSelection } from '../native-desktop/native-contract';
import { useNativeMatchday } from '../native-desktop/useNativeMatchday';
import NativeScoutStatus from '../native-desktop/NativeScoutStatus';
import SquadIssue from '../squad-planner/components/SquadIssue';

type Props={readonly plan:SquadPlanConfig;readonly solution:SquadSolution|null}&
  ({readonly roster:readonly PlayerExport[];readonly binding:GetFootballWorkbenchBinding}|{readonly native:NativeSourceSelection;readonly binding?:GetFootballWorkbenchBinding;readonly visible:boolean});

export function MatchdayContingency(props:Props) {
  const {plan,solution}=props;
  const roster='roster' in props?props.roster:undefined;
  const native='native' in props?props.native:undefined;
  const visible='visible' in props?props.visible:true;
  const { t } = useTranslation();
  const [absent, setAbsent] = useState<readonly string[]>([]);
  const [strategy, setStrategy] = useState<ContingencyStrategy>('preserve-slots');
  const web = useMemo(() => roster?buildMatchdayContingency(roster, plan, solution, absent, strategy):null, [roster, plan, solution, absent, strategy]);
  const remote=useNativeMatchday<'contingency'>(native, visible&&native&&solution?.complete&&absent.length
    ?{request:{kind:'contingency',plan,absentIds:absent,strategy},baseline:solution}:null);
  const result=web??remote.data;
  if (!solution?.complete) return <p role="status">{t('A complete starting eleven is required.')}</p>;
  const bySlot = new Map(result?.solution.lineup.map(entry => [entry.slot.id, entry]));
  return <div className="editor-section">
    <h3>{t('Matchday contingency')}</h3>
    <p className="module-disclaimer">{t('Mark up to three starters unavailable as a hypothetical pre-match scenario. Fitness, registration and live substitutions are not verified. Plan A/B and the save are unchanged.')}</p>
    <div className="editor-diff-wrap" tabIndex={0} role="region" aria-label={t('Matchday selection')}><table className="compare-table matchday-selection-table" aria-label={t('Matchday selection')}>
      <thead><tr><th scope="col">{t('Position')}</th><th scope="col">{t('Starting eleven')}</th><th scope="col">{t('Absent')}</th><th scope="col">{t('Plan C')}</th></tr></thead>
      <tbody>{solution.lineup.map(entry => {
        const checked = absent.includes(entry.playerId);
        const next = bySlot.get(entry.slot.id);
        return <tr key={entry.slot.id}><th scope="row">{entry.slot.label}</th><td>{entry.name} · {entry.roleScore}</td>
          <td><input type="checkbox" aria-label={t('Mark {{name}} unavailable', { name: entry.name })} checked={checked}
            disabled={!checked && absent.length >= MAX_MATCHDAY_ABSENCES} onChange={event => setAbsent(previous => event.target.checked ? [...previous, entry.playerId] : previous.filter(id => id !== entry.playerId))}/></td>
          <td>{next ? `${next.name} · ${next.roleScore}` : '—'}</td></tr>;
      })}</tbody>
    </table></div>
    <label className="editor-field"><span>{t('Contingency strategy')}</span><select value={strategy} onChange={event => setStrategy(event.target.value as ContingencyStrategy)}>
      <option value="preserve-slots">{t('Preserve remaining positions')}</option><option value="reorganize">{t('Reorganize eligible players')}</option>
    </select></label>
    <Button type="button" onClick={() => setAbsent([])} disabled={absent.length === 0}>{t('Clear absences')}</Button>
    {props.binding&&<SavedWorkbenchControls binding={props.binding} kind="contingency" value={{ absentIds: absent, strategy }}
      onRestore={value => { setAbsent(value.absentIds); setStrategy(value.strategy); }}
      describe={value => t('{{count}} selected absences', { count: value.absentIds.length })}/>}
    <NativeScoutStatus {...remote} message="Calculating native matchday report…"/>
    {result && <div role="status">
      <p><strong>{t(result.solution.complete ? 'Starting eleven ready' : 'Starting eleven incomplete')}</strong></p>
      {result.comparison.comparable ? <dl className="editor-profile-grid">
        <div><dt>{t('Position assignments changed')}</dt><dd>{result.comparison.changedSlots}</dd></div>
        <div><dt>{t('Role-fit point difference')}</dt><dd>{result.comparison.roleFitDelta}</dd></div>
        <div><dt>{t('Contingency substitutes')}</dt><dd>{result.incoming.map(entry => entry.name).join(', ') || '—'}</dd></div>
      </dl> : <SquadIssue reason={result.solution.reason}/>}
      {result.releasedPins.length > 0 && <p>{t('Pinned unavailable starters are released in Plan C only.')}</p>}
      <p className="module-disclaimer">{t('Role-fit estimates are not match outcome predictions.')}</p>
    </div>}
  </div>;
}
