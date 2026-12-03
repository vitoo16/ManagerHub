import { MatchReviewSummary } from './MatchReviewSummary';
import { SavedWorkbenchControls } from '../SavedWorkbenchControls';
import type { GetFootballWorkbenchBinding } from '../useFootballWorkbenchBinding';
import { useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import {buildMatchReviewContext,buildMatchReviewFromContext,createMatchReviewCsv,matchReviewFilename,type MatchReviewInput} from '@managerhub/domain/match-review';
import type {PlayerDataset} from '@managerhub/domain/player-import';
import type {SquadPlanConfig,SquadPlanKey} from '@managerhub/domain/squad-scenarios';
import type {SquadSolution} from '@managerhub/domain/squad-optimizer';
import type {NativeSourceSelection} from '../native-desktop/native-contract';
import {useNativeMatchday} from '../native-desktop/useNativeMatchday';
import NativeScoutStatus from '../native-desktop/NativeScoutStatus';
import { Button } from '@managerhub/ui';
import { useReportExport } from '../../useReportExport';

const NUMBERS = [
  ['goalsFor', 'Goals for', 99], ['goalsAgainst', 'Goals against', 99],
  ['shotsFor', 'Shots for', 999], ['shotsAgainst', 'Shots against', 999], ['possession', 'Possession (%)', 100]
] as const;
const NOTES = [['intention', 'Intended approach'], ['observation', 'Observed match notes'], ['nextAdjustment', 'Next adjustment']] as const;

type Props={readonly plan:SquadPlanConfig;readonly active:SquadPlanKey;readonly solution:SquadSolution|null}&
  ({readonly dataset:PlayerDataset;readonly binding:GetFootballWorkbenchBinding}|{readonly native:NativeSourceSelection;readonly binding?:GetFootballWorkbenchBinding;readonly visible:boolean});
export function MatchReviewPanel(props:Props) {
  const {plan,active,solution}=props;
  const dataset='dataset' in props?props.dataset:null;
  const native='native' in props?props.native:undefined;
  const { t } = useTranslation();
  const [draft, setDraft] = useState<MatchReviewInput>(() => ({ opponent: '', matchDate: '', goalsFor: null, goalsAgainst: null,
    shotsFor: null, shotsAgainst: null, possession: null, intention: '', observation: '', nextAdjustment: '' }));
  const {exporting, exportError, exportNotice, exportReport} = useReportExport('Could not create this report. Your squad plans are unchanged.', native?.id ?? dataset);
  const web=useMemo(()=>dataset?buildMatchReviewContext(dataset,plan,active,solution):null,[dataset,plan,active,solution]);
  const remote=useNativeMatchday<'review'>(native,'native' in props&&props.visible&&solution?.complete?
    {request:{kind:'review',plan,active},baseline:solution}:null);
  const context=native?remote.data:web;
  const report=useMemo(()=>buildMatchReviewFromContext(context,draft),[context,draft]);
  if (!solution?.complete) return <p role="status">{t('A complete starting eleven is required.')}</p>;
  return <div className="editor-section">
    <h3>{t('Post-match review')}</h3>
    <p className="module-disclaimer">{t('Record your own match observations against the currently selected draft XI. Blank metrics remain unknown. Actual lineup, event data, xG and PPDA are not decoded; these notes are not verified match data.')}</p>
    <p>{t('Plan')} {active} · {plan.formation} · {t('Assigned starting eleven')}</p>
    <NativeScoutStatus {...remote} message="Calculating native matchday report…"/>
    <div className="editor-field-grid">
      <label className="editor-field"><span>{t('Opponent name')}</span><input value={draft.opponent} maxLength={120} onChange={event => setDraft(previous => ({ ...previous, opponent: event.target.value }))}/></label>
      <label className="editor-field"><span>{t('Observed match date')}</span><input type="date" value={draft.matchDate} onChange={event => setDraft(previous => ({ ...previous, matchDate: event.target.value }))}/></label>
      {NUMBERS.map(([key, label, max]) => <label key={key} className="editor-field"><span>{t(label)}</span>
        <input type="number" min={0} max={max} step={1} value={draft[key] ?? ''} placeholder="—" onChange={event => setDraft(previous => ({ ...previous, [key]: event.target.value === '' ? null : Number(event.target.value) }))}/></label>)}
    </div>
    <div className="matchday-review-notes">{NOTES.map(([key, label]) => <label className="editor-field" key={key}><span>{t(label)}</span><textarea rows={3} maxLength={2000}
      value={draft[key]} onChange={event => setDraft(previous => ({ ...previous, [key]: event.target.value }))}/></label>)}</div>
    {context&&!report && <p role="status">{t('Enter an opponent, valid match date and at least one observation. Complete both score fields if recording a score.')}</p>}
    <Button type="button" disabled={!report || exporting} onClick={() => {
      if (!report) return;
      void exportReport(() => createMatchReviewCsv(report), matchReviewFilename(report.fileName));
    }}>{t('Export match review as CSV')}</Button>
    {props.binding&&<SavedWorkbenchControls binding={props.binding} kind="review" value={draft} canSave={report !== null}
      onRestore={setDraft} describe={value => value.matchDate + ' · ' + value.opponent}
      renderSummary={records => <MatchReviewSummary records={records}/>}/>}
    {exportError && <p role="alert">{t(exportError)}</p>}
    {exportNotice && <p role="status">{t(exportNotice)}</p>}
  </div>;
}
