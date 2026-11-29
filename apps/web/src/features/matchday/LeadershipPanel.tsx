import { SavedWorkbenchControls } from '../SavedWorkbenchControls';
import type { GetFootballWorkbenchBinding } from '../useFootballWorkbenchBinding';
import { useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { buildLeadershipCandidates, type PlayerExport, type SquadSolution } from '@managerhub/domain';
import { Button } from '@managerhub/ui';

export function LeadershipPanel({ roster, solution, binding }: { readonly roster: readonly PlayerExport[]; readonly solution: SquadSolution | null; readonly binding: GetFootballWorkbenchBinding }) {
  const { t } = useTranslation();
  const report = useMemo(() => buildLeadershipCandidates(roster, solution), [roster, solution]);
  const [captain, setCaptain] = useState('');
  const [vice, setVice] = useState('');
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
    <SavedWorkbenchControls binding={binding} kind="leadership" value={{ captainId: currentCaptain, viceId: currentVice }}
      canSave={report.candidates.length > 0} onRestore={value => { setCaptain(value.captainId); setVice(value.viceId); }}/>
    <p>{t('Missing leadership inputs')}: {report.missing}</p>
    <div className="editor-diff-wrap"><table className="compare-table" aria-label={t('Leadership candidates')}>
      <thead><tr><th scope="col">{t('Name')}</th><th scope="col">{t('Position')}</th><th scope="col">{t('Age')}</th><th scope="col">{t('Leadership')}</th><th scope="col">{t('Teamwork')}</th><th scope="col">{t('Proposed role')}</th></tr></thead>
      <tbody>{rows.map(row => <tr key={row.id}><th scope="row">{row.name}</th><td>{row.slot}</td><td>{row.age ?? '—'}</td><td>{row.leadership ?? '—'}</td><td>{row.teamwork ?? '—'}</td><td>{row.id === currentCaptain ? t('Captain') : row.id === currentVice ? t('Vice captain') : '—'}</td></tr>)}</tbody>
    </table></div>
  </div>;
}
