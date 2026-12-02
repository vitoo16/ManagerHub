import { SavedWorkbenchControls } from '../SavedWorkbenchControls';
import type { GetFootballWorkbenchBinding } from '../useFootballWorkbenchBinding';
import { useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { ATTRIBUTE_LABELS, type PlayerExport } from '@managerhub/domain/player-import';
import {buildTrainingFocus} from '@managerhub/domain/training-focus';
import type {SquadSolution} from '@managerhub/domain/squad-optimizer';
import type {SquadPlanConfig} from '@managerhub/domain/squad-scenarios';
import type {NativeSourceSelection} from '../native-desktop/native-contract';
import {useNativeMatchday} from '../native-desktop/useNativeMatchday';
import NativeScoutStatus from '../native-desktop/NativeScoutStatus';
import { Button } from '@managerhub/ui';

type Props={readonly solution:SquadSolution|null;readonly onOpenPlayer?:(uid:number)=>void}&
  ({readonly roster:readonly PlayerExport[];readonly binding:GetFootballWorkbenchBinding}|{readonly native:NativeSourceSelection;readonly binding?:GetFootballWorkbenchBinding;readonly visible:boolean;readonly plan:SquadPlanConfig});
export function TrainingFocusPanel(props:Props) {
  const {solution,onOpenPlayer}=props;
  const roster='roster' in props?props.roster:null;
  const native='native' in props?props.native:undefined;
  const { t } = useTranslation();
  const [benchmark, setBenchmark] = useState(15);
  const web = useMemo(() => roster?buildTrainingFocus(roster, solution, benchmark):null, [roster, solution, benchmark]);
  const remote=useNativeMatchday<'training'>(native,'native' in props&&props.visible&&solution?.complete?
    {request:{kind:'training',plan:props.plan,benchmark},baseline:solution}:null);
  const report=native?remote.data:web;
  if (!solution?.complete||(!native&&!report)) return <p role="status">{t('A complete starting eleven is required.')}</p>;
  const teamPriorities = report?.team.filter(row => row.priority > 0 || row.missing > 0).slice(0, 8)??[];
  return <div className="editor-section">
    <h3>{t('Training focus')}</h3>
    <p className="module-disclaimer">{t('Prioritize observed attribute gaps against the selected reference and the current role weights. No training schedule, fatigue, injury risk or improvement is inferred.')}</p>
    <label className="editor-field"><span>{t('Training reference attribute')}</span><select value={benchmark} onChange={event => setBenchmark(Number(event.target.value))}>
      {Array.from({ length: 20 }, (_, i) => i + 1).map(value => <option key={value}>{value}</option>)}
    </select></label>
    {props.binding&&<SavedWorkbenchControls binding={props.binding} kind="training" value={benchmark} onRestore={setBenchmark}
      describe={value => t('Training reference attribute') + ': ' + value}/>}
    <NativeScoutStatus {...remote} message="Calculating native matchday report…"/>
    {report&&<>
    <div className="editor-diff-wrap" role="region" aria-label={t('Team training priorities')} tabIndex={0}><table className="compare-table matchday-training-team" aria-label={t('Team training priorities')}>
      <thead><tr><th scope="col">{t('Attribute')}</th><th scope="col">{t('Weighted gap total')}</th><th scope="col">{t('Players below reference')}</th><th scope="col">{t('Observed')}</th><th scope="col">{t('Missing')}</th></tr></thead>
      <tbody>{teamPriorities.map(row => <tr key={row.key}>
        <th scope="row">{t(ATTRIBUTE_LABELS[row.key])}</th><td>{row.observed ? row.priority : '—'}</td><td>{row.observed ? row.affected : '—'}</td><td>{row.observed}</td><td>{row.missing}</td>
      </tr>)}</tbody>
    </table></div>
    {teamPriorities.length === 0 && <p role="status">{t('No observed training gaps at this reference.')}</p>}
    <div className="editor-diff-wrap" role="region" aria-label={t('Individual training priorities')} tabIndex={0}><table className="compare-table matchday-training-players" aria-label={t('Individual training priorities')}>
      <thead><tr><th scope="col">{t('Name')}</th><th scope="col">{t('Role')}</th><th scope="col">{t('Focus attributes')}</th><th scope="col">{t('Missing')}</th><th scope="col">{t('Development')}</th></tr></thead>
      <tbody>{report.rows.map(row => <tr key={row.assignment.slot.id}><th scope="row">{row.assignment.name}</th><td>{t(row.roleTitle)}</td>
        <td>{row.priorities.slice(0, 3).map(item => `${t(ATTRIBUTE_LABELS[item.key])} ${item.value}/20`).join(' · ') || '—'}</td><td>{row.missing}</td>
        <td>{onOpenPlayer && row.nativeId !== null && <Button type="button" variant="quiet" aria-label={`${t('Open in Player Lab')} · ${row.assignment.name}`} onClick={() => onOpenPlayer(row.nativeId!)}>{t('Open in Player Lab')}</Button>}</td>
      </tr>)}</tbody>
    </table></div>
    </>}
  </div>;
}
