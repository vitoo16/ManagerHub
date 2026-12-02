import { useEffect, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { ATTRIBUTE_LABELS, planSetPieceRoles, SET_PIECE_ROUTINES, type PlayerExport, type SetPiecePlan, type SetPieceRoutine, type SquadSolution } from '@managerhub/domain';
import { Button, Icon, Status, Surface } from '@managerhub/ui';
import { nativeSelection, nativeSelectionError } from '../../native-desktop/native-transport';
import type { NativeSourceSelection } from '../../native-desktop/native-contract';
import '../../../i18n/register-set-piece-i18n';
import '../../save-session/save-session.css';

type Props = {solution: SquadSolution | null} & (
  {roster: readonly PlayerExport[]; native?: never; visible?: never} |
  {native: NativeSourceSelection; visible: boolean; roster?: never}
);
type Result = {
  id:string; solution:SquadSolution; routine:SetPieceRoutine; preferences:Readonly<Record<string,string>>;
  plan?:SetPiecePlan|null; error?:string;
};

export default function SetPiecePlanner({ roster, native, visible, solution }: Props) {
  const { t } = useTranslation();
  const [routine, setRoutine] = useState<SetPieceRoutine>('corner-attack');
  const [preferences, setPreferences] = useState<Record<string, string>>({});
  const [result,setResult] = useState<Result|null>(null);
  const [retry,setRetry] = useState(0);
  const browserPlan = useMemo(() => roster ? planSetPieceRoles(roster, solution, routine, preferences) : null,
    [roster, solution, routine, preferences]);

  useEffect(()=>{
    if (!native || !visible || !solution?.complete) return;
    let disposed=false;
    let timer:ReturnType<typeof setTimeout>;
    const request={id:native.id,solution,routine,preferences};
    const compute=async(attempt:number)=>{
      try {
        const plan=await nativeSelection.setPiece(native,solution,routine,preferences);
        if (!disposed) setResult({...request,plan});
      } catch(error) {
        if (disposed) return;
        if (error==='busy' && attempt<8) timer=setTimeout(()=>void compute(attempt+1),150);
        else setResult({...request,error:nativeSelectionError(error)});
      }
    };
    timer=setTimeout(()=>void compute(0),80);
    return ()=>{disposed=true;clearTimeout(timer);};
  },[native,visible,solution,routine,preferences,retry]);

  const scope = result?.id===native?.id && result?.solution===solution && result?.routine===routine ? result : null;
  const current = scope?.preferences===preferences ? scope : null;
  const pending = Boolean(native && solution?.complete && !current);
  // Candidate facts depend on the revision, XI and routine, not the manual
  // selection. Keep the controls stable while waiting, never show stale assignments.
  const plan = native ? scope?.plan ?? null : browserPlan;
  const calculated = !native || Boolean(current?.plan);
  const error = current?.error;

  return <Surface className="editor-section set-piece-planner" aria-busy={pending}>
    <div className="set-piece-planner__header">
      <div>
        <h3>{t('Set piece planning')}</h3>
        <p className="module-disclaimer">{t('Specialist roles for the current XI, based on fully observed visible attributes. These are suggested assignments, not native instructions or match outcome predictions. Opponent matchups need match data.')}</p>
      </div>
      <label className="editor-field"><span>{t('Set piece routine')}</span><select value={routine} onChange={event => {
        setRoutine(event.currentTarget.value as SetPieceRoutine); setPreferences({});
      }}>{Object.entries(SET_PIECE_ROUTINES).map(([id, item]) => <option key={id} value={id}>{t(item.label)}</option>)}</select></label>
    </div>
    {pending && <p role="status">{t('Calculating native set piece assignments…')}</p>}
    {error && <div className="set-piece-planner__status"><p role="alert">{t(error)}</p>
      <Button type="button" onClick={()=>{setResult(null);setRetry(value=>value+1);}}>{t('Retry')}</Button></div>}
    {!pending && !error && !plan && <p role="status">{t('A complete starting eleven is required.')}</p>}
    {plan && <>
      {calculated && <div className="set-piece-planner__status" role="status">
        <Status tone={plan.complete?'positive':'warning'}>{t(plan.complete ? 'Specialists assigned' : 'Incomplete specialist assignments')}</Status>
        <span>{plan.roles.filter(row=>row.assignment).length}/{plan.roles.length}</span>
      </div>}
      <div className="set-piece-planner__cards">
        {plan.roles.map(({ role, assignment, candidates }) => <section key={role.id} className="set-piece-planner__role">
          <div className="set-piece-planner__role-heading"><h4>{t(role.title)}</h4><Icon name="shield" size={16}/></div>
          <div className="set-piece-planner__assignment">
            <strong>{calculated ? assignment?.name ?? '—' : '…'}</strong>
            {calculated && assignment && <span>{assignment.score}<small>/100</small></span>}
          </div>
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
          {calculated && assignment && <dl className="set-piece-planner__evidence">{assignment.evidence.map(({ attribute, value, weight }) =>
            <div key={attribute}><dt>{t(ATTRIBUTE_LABELS[attribute])}</dt><dd>{value}/20 <span>×{weight}</span></dd></div>)}</dl>}
        </section>)}
      </div>
      <Button type="button" onClick={() => setPreferences({})} disabled={Object.keys(preferences).length === 0}>{t('Reset assignments')}</Button>
    </>}
  </Surface>;
}
