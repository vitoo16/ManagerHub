import { SavedWorkbenchControls } from '../SavedWorkbenchControls';
import type { GetFootballWorkbenchBinding } from '../useFootballWorkbenchBinding';
import { useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { buildLeadershipCandidates, type PlayerExport, type SquadPlanConfig, type SquadSolution } from '@managerhub/domain';
import { Button } from '@managerhub/ui';
import type { NativeSourceSelection } from '../native-desktop/native-contract';
import { useNativeMatchday } from '../native-desktop/useNativeMatchday';
import NativeScoutStatus from '../native-desktop/NativeScoutStatus';

type Props={readonly solution:SquadSolution|null}&
  ({readonly roster:readonly PlayerExport[];readonly binding:GetFootballWorkbenchBinding}|{readonly native:NativeSourceSelection;readonly binding?:GetFootballWorkbenchBinding;readonly visible:boolean;readonly plan:SquadPlanConfig});
export function LeadershipPanel(props:Props) {
  const {solution}=props;
  const roster='roster' in props?props.roster:undefined;
  const native='native' in props?props.native:undefined;
  const { t } = useTranslation();
  const web = useMemo(() => roster?buildLeadershipCandidates(roster, solution):null, [roster, solution]);
  const remote=useNativeMatchday<'leadership'>(native,'native' in props&&props.visible&&solution?.complete
    ?{request:{kind:'leadership',plan:props.plan},baseline:solution}:null);
  const report=web??remote.data;
  const [captain, setCaptain] = useState('');
  const [vice, setVice] = useState('');
  if (remote.loading||remote.error) return <NativeScoutStatus {...remote} message="Calculating native matchday report…"/>;
  if (!report) return <p role="status">{t('A complete starting eleven is required.')}</p>;
  const rows = [...report.candidates, ...report.rows.filter(row => row.leadership === null || row.teamwork === null)];
  const suggestedCaptain = report.candidates[0]?.id ?? '';
  const currentCaptain = report.candidates.some(row => row.id === captain) ? captain : suggestedCaptain;
  const remaining = report.candidates.filter(row => row.id !== currentCaptain);
  const currentVice = remaining.some(row => row.id === vice) ? vice : remaining[0]?.id ?? '';
  return <div className="editor-section">
    <h3>{t('Leadership planning')}</h3>
    <p className="module-disclaimer">{t('Starter candidates are ordered by observed Leadership, then Teamwork. This is not native captaincy, hierarchy, morale or a personality assessment.')}</p>
    <div className="editor-field-grid">
      <label className="editor-field"><span>{t('Proposed captain')}</span><select disabled={!report.candidates.length} value={currentCaptain} onChange={event => { const id = event.target.value; setCaptain(id); if (vice === id) setVice(''); }}>
        {!report.candidates.length && <option value="">—</option>}{report.candidates.map(row => <option key={row.id} value={row.id}>{row.name}</option>)}
      </select></label>
      <label className="editor-field"><span>{t('Proposed vice captain')}</span><select disabled={!remaining.length} value={currentVice} onChange={event => setVice(event.target.value)}>
        {!remaining.length && <option value="">—</option>}{remaining.map(row => <option key={row.id} value={row.id}>{row.name}</option>)}
      </select></label>
    </div>
    <Button type="button" disabled={!captain && !vice} onClick={() => { setCaptain(''); setVice(''); }}>{t('Reset recommendations')}</Button>
    {props.binding&&<SavedWorkbenchControls binding={props.binding} kind="leadership" value={{ captainId: currentCaptain, viceId: currentVice }}
      canSave={report.candidates.length > 0} onRestore={value => { setCaptain(value.captainId); setVice(value.viceId); }}/>}
    <p>{t('Missing leadership inputs')}: {report.missing}</p>
    <div className="editor-diff-wrap" tabIndex={0} role="region" aria-label={t('Leadership candidates')}><table className="compare-table matchday-leadership-table" aria-label={t('Leadership candidates')}>
      <thead><tr><th scope="col">{t('Name')}</th><th scope="col">{t('Position')}</th><th scope="col">{t('Age')}</th><th scope="col">{t('Leadership')}</th><th scope="col">{t('Teamwork')}</th><th scope="col">{t('Proposed role')}</th></tr></thead>
      <tbody>{rows.map(row => <tr key={row.id}><th scope="row">{row.name}</th><td>{row.slot}</td><td>{row.age ?? '—'}</td><td>{row.leadership ?? '—'}</td><td>{row.teamwork ?? '—'}</td><td>{row.id === currentCaptain ? t('Captain') : row.id === currentVice ? t('Vice captain') : '—'}</td></tr>)}</tbody>
    </table></div>
  </div>;
}
