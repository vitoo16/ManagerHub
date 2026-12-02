import { useEffect, useId, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { FORMATIONS, type SquadPlanConfig, type SquadSolution } from '@managerhub/domain';
import { Button, Surface } from '@managerhub/ui';
import type { NativeSourceSelection } from './native-contract';
import { nativeSelection, nativeSelectionError } from './native-transport';
import type { NativeSquadCandidates } from './native-squad-contract';
import { getRoleTitle } from '../squad-planner/getRoleTitle';
import { ReportPagination, reportPage } from '../ReportPagination';
import SquadIssue from '../squad-planner/components/SquadIssue';

type Props = {
  selected:NativeSourceSelection;
  plan:SquadPlanConfig;
  solution:SquadSolution|null;
  busy:boolean;
  onPin:(slotId:string,playerId:string|null)=>void;
  onExclude:(playerId:string,excluded:boolean)=>void;
  onClear:()=>void;
};
type Search = {id:string;formation:SquadPlanConfig['formation'];slotId:string|null;term:string};
type Result = {request:Search;data?:NativeSquadCandidates;error?:string};

export default function NativeSquadConstraints({selected,plan,solution,busy,onPin,onExclude,onClear}:Props) {
  const {t}=useTranslation();
  const groupId=useId();
  const slots=FORMATIONS[plan.formation];
  const [slotId,setSlotId]=useState<string|null>(slots[0]!.id);
  const slot=slots.find(item=>item.id===slotId);
  const validSlotId=slot?.id ?? null;
  const [term,setTerm]=useState('');
  const [request,setRequest]=useState<Search|null>(null);
  const [result,setResult]=useState<Result|null>(null);
  const currentRequest=request?.id===selected.id && request.formation===plan.formation && request.slotId===validSlotId ? request : null;
  const current=result?.request===currentRequest ? result : null;
  const searching=!!currentRequest && !current;
  useEffect(()=>{
    if (!currentRequest) return;
    let disposed=false;
    void nativeSelection.squadCandidates(selected,currentRequest.formation,currentRequest.slotId,currentRequest.term)
      .then(data=>{if(!disposed)setResult({request:currentRequest,data});})
      .catch(error=>{if(!disposed)setResult({request:currentRequest,error:nativeSelectionError(error)});});
    return ()=>{disposed=true;};
  },[selected,currentRequest]);
  const clearSearch=()=>{setRequest(null);setResult(null);};
  const exclusions=new Set(plan.excludedPlayerIds);
  const [excludedPage,setExcludedPage]=useState(0);
  const range=reportPage(plan.excludedPlayerIds.length,excludedPage,12);
  return <Surface className="squad-edit-card native-squad-constraints">
    <div className="squad-card-heading"><span>{t('Manager constraints')}</span><Button variant="quiet" disabled={busy || searching} onClick={onClear}>{t('Clear all constraints')}</Button></div>
    <p className="module-disclaimer">{t('Pin an observed, eligible player to a position or exclude a player from selection. Every edit recalculates the entire XI.')}</p>
    {!solution?.complete && solution && <SquadIssue reason={solution.reason}/>}
    <div className="native-squad-constraint-summary">
      <strong>{t('Lock player positions')}</strong>
      <div className="squad-lock-list">
        {Object.entries(plan.lockedSlots).map(([id,playerId])=><div className="native-squad-pin" key={id}>
          <div><strong>{slots.find(s=>s.id===id)?.label ?? id}</strong><small>{solution?.lineup.find(a=>a.playerId===playerId)?.name ?? playerId}</small></div>
          <Button variant="quiet" disabled={busy || searching} onClick={()=>onPin(id,null)} aria-label={t('Remove lock {{slot}}',{slot:id})}>{t('Remove')}</Button>
        </div>)}
        {Object.keys(plan.lockedSlots).length===0 && <small>{t('Automatic selection')}</small>}
      </div>
      <strong>{t('Exclude players')} · {exclusions.size}</strong>
      {plan.excludedPlayerIds.length > 0 && <div className="native-squad-excluded">
        {plan.excludedPlayerIds.slice(range.start,range.end).map(id=><Button key={id} variant="quiet" disabled={busy || searching}
          onClick={()=>onExclude(id,false)}>{t('Remove exclusion')} · {id.slice(13)}</Button>)}
      </div>}
      <ReportPagination label={t('Exclude players')} range={range} onChange={setExcludedPage}/>
    </div>
    <form className="native-squad-search" onSubmit={event=>{
      event.preventDefault(); if(busy || searching)return;
      setResult(null);setRequest({id:selected.id,formation:plan.formation,slotId:validSlotId,term:term.trim()});
    }}>
      <label className="squad-editor-filter" htmlFor={groupId+'-slot'}>{t('Selection task')}
        <select aria-label={t('Selection task')} id={groupId+'-slot'} value={validSlotId??''} onChange={event=>{clearSearch();setSlotId(event.target.value||null);}}>
          {slots.map(item=><option value={item.id} key={item.id}>{t('Lock')} {item.label} · {t(getRoleTitle(item.roleId))}</option>)}
          <option value="">{t('Exclude players')}</option>
        </select>
      </label>
      <label className="squad-editor-filter" htmlFor={groupId+'-search'}>{t('Search name, club or exported position…')}
        <input id={groupId+'-search'} type="search" value={term} maxLength={64} onChange={event=>{clearSearch();setTerm(event.target.value);}}/>
      </label>
      <Button variant="primary" type="submit" disabled={busy || searching}>{t('Search')}</Button>
    </form>
    {searching && <p role="status">{t('Loading…')}</p>}
    {current?.error && <p role="alert">{t(current.error)}</p>}
    {current?.data && <>
      <p className="module-disclaimer">{t('Showing {{shown}} of {{total}} candidates',{shown:current.data.records.length,total:current.data.total})}</p>
      {current.data.records.length===0 && <p>{t('No players match your search.')}</p>}
      <div className="native-squad-candidates" role="region" aria-label={t('Squad candidates')} tabIndex={0}>
        {current.data.records.map(row=><div className="native-squad-candidate" key={row.playerId}>
          <div><strong>{row.name}</strong><small>{row.position}{row.coverage!==null ? ' · '+Math.round(row.coverage*100)+'% '+t('attribute coverage'):''}</small></div>
          {row.score!==null && <strong className="native-squad-fit">{row.score}<small> / 100</small></strong>}
          <Button variant="quiet" disabled={busy || searching || (slot!==undefined && (exclusions.has(row.playerId) ||
            Object.entries(plan.lockedSlots).some(([id,value])=>id!==slot.id && value===row.playerId)))}
            onClick={()=>slot?onPin(slot.id,plan.lockedSlots[slot.id]===row.playerId?null:row.playerId):onExclude(row.playerId,!exclusions.has(row.playerId))}>
            {t(slot ? plan.lockedSlots[slot.id]===row.playerId?'Remove lock':'Lock' : exclusions.has(row.playerId)?'Remove exclusion':'Exclude')}
          </Button>
        </div>)}
      </div>
    </>}
  </Surface>;
}
