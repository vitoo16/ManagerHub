import { useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { ATTRIBUTE_LABELS, planSetPieceRoles, SET_PIECE_ROUTINES, type PlayerExport, type SetPieceRoutine, type SquadSolution } from '@managerhub/domain';
import { Button, Surface } from '@managerhub/ui';
import { registerSetPieceI18n } from '../../../i18n/register-set-piece-i18n';
import '../../save-session/save-session.css';

registerSetPieceI18n();

export default function SetPiecePlanner({ roster, solution }: {
  readonly roster: readonly PlayerExport[];
  readonly solution: SquadSolution | null;
}) {
  const { t } = useTranslation();
  const [routine, setRoutine] = useState<SetPieceRoutine>('corner-attack');
  const [preferences, setPreferences] = useState<Record<string, string>>({});
  const plan = useMemo(() => planSetPieceRoles(roster, solution, routine, preferences), [roster, solution, routine, preferences]);
  return <Surface className="editor-section">
    <h3>{t('Set piece planning')}</h3>
    <p className="module-disclaimer">{t('Specialist roles for the current XI, based on fully observed visible attributes. These are suggested assignments, not native instructions or match outcome predictions. Opponent matchups need match data.')}</p>
    <label className="editor-field"><span>{t('Set piece routine')}</span><select value={routine} onChange={event => {
      setRoutine(event.currentTarget.value as SetPieceRoutine); setPreferences({});
    }}>{Object.entries(SET_PIECE_ROUTINES).map(([id, item]) => <option key={id} value={id}>{t(item.label)}</option>)}</select></label>
    {!plan ? <p role="status">{t('A complete starting eleven is required.')}</p> : <>
      <p role="status">{t(plan.complete ? 'Specialists assigned' : 'Incomplete specialist assignments')}</p>
      <div className="editor-profile-grid">
        {plan.roles.map(({ role, assignment, candidates }) => <div key={role.id}>
          <h4>{t(role.title)}</h4><p>{assignment ? `${assignment.name} · ${assignment.score}/100` : '—'}</p>
          <label className="editor-field"><span>{t('Choose specialist')} · {t(role.title)}</span>
            <select value={preferences[role.id] ?? ''} onChange={event => {
              const id = event.currentTarget.value;
              setPreferences(previous => {
                const next = Object.fromEntries(Object.entries(previous).filter(([key, value]) => key !== role.id && (!id || value !== id)));
                return id ? { ...next, [role.id]: id } : next;
              });
            }}><option value="">{t('Automatic')}</option>
              {candidates.map(candidate => <option key={candidate.playerId} value={candidate.playerId}>{candidate.name} · {candidate.score}/100</option>)}
            </select>
          </label>
          <small>{t('Eligible specialists')}: {candidates.length}/10</small>
          {assignment && <ul>{assignment.evidence.map(({ attribute, value, weight }) => <li key={attribute}>{t(ATTRIBUTE_LABELS[attribute])}: {value}/20 · ×{weight}</li>)}</ul>}
        </div>)}
      </div>
      <Button type="button" onClick={() => setPreferences({})} disabled={Object.keys(preferences).length === 0}>{t('Reset assignments')}</Button>
    </>}
  </Surface>;
}
