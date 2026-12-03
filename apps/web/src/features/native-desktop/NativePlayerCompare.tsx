import { useId, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button, Surface } from '@managerhub/ui';
import type { NativeSourceSelection } from './native-contract';
import type { NativePlayerRecord } from './native-person-contract';
import { nativeSelection } from './native-transport';
import { useNativeRead } from './useNativeRead';
import PlayerComparisonResults, { type ComparisonPlayer, type CompareSection } from '../player-lab/components/PlayerComparisonResults';

type Candidate = {uid:number;name:string;club:string|null};
type SearchRequest = {search:string;clubUid:number|null;primaryUid:number};

async function candidates(selection:NativeSourceSelection,request:SearchRequest):Promise<Candidate[]> {
  const page=await nativeSelection.people(selection.id,'player',0,31,{search:request.search,clubUid:request.clubUid,sort:'name_asc'});
  return page.records.filter(row=>row.identity.uid!==request.primaryUid).slice(0,30).map(row=>({
    uid:row.identity.uid,name:row.identity.name||String(row.identity.uid),club:row.clubName
  }));
}

function comparisonPlayer(record:NativePlayerRecord):ComparisonPlayer {
  return {name:record.identity.name||record.fullName||String(record.identity.uid),attributes:record.attributes};
}

async function candidateDetail(selection:NativeSourceSelection,request:{uid:number}):Promise<ComparisonPlayer> {
  const response=await nativeSelection.detail(selection.id,'player',request.uid,selection.context.mode);
  if(response.kind!=='player') throw 'invalid_query';
  // Do not retain the private detail in a second comparison state.
  return comparisonPlayer(response.record);
}

async function compareRoles(selection:NativeSourceSelection,request:{primary:number;other:number}) {
  const primary=await nativeSelection.roles(selection.id,request.primary);
  const other=await nativeSelection.roles(selection.id,request.other);
  return {primary,other};
}

export default function NativePlayerCompare({selection,primary}: {
  selection:NativeSourceSelection;primary:NativePlayerRecord;
}) {
  const {t}=useTranslation();
  const id=useId();
  const [query,setQuery]=useState('');
  const [clubOnly,setClubOnly]=useState(false);
  const [chosen,setChosen]=useState<Candidate|null>(null);
  const [section,setSection]=useState<CompareSection>('attributes');
  const primaryUid=primary.identity.uid;
  const club=selection.context.managedClub;
  const search=useNativeRead(selection,{search:query.trim(),clubUid:clubOnly?club?.uid??null:null,primaryUid},candidates);
  const candidate=useNativeRead(selection,chosen?{uid:chosen.uid}:null,candidateDetail);
  const roles=useNativeRead(selection,section==='roles'&&chosen&&candidate.data?{primary:primaryUid,other:chosen.uid}:null,compareRoles);
  const options=search.data??[];
  return <Surface className="scout-panel native-compare-active" role="region" aria-label={t('Head-to-head analysis')}>
    <div className="scout-panel__title">{t('Head-to-head analysis')} <span>{t('Same native save · Observed attributes only')}</span></div>
    <p className="module-disclaimer">{t('Compare observed attributes and product-authored role-fit estimates. Game CA/PA, transfer value, actual positional familiarity and scouting certainty are not part of this comparison.')}</p>
    {selection.context.mode==='editor'&&<p className="module-disclaimer">{t('Attribute comparison uses original source values; Role Fit uses staged Editor attributes.')}</p>}
    <div className="compare-selector">
      <label htmlFor={id+'-search'}>{t('Search name or UID')}</label>
      <input id={id+'-search'} type="search" maxLength={128} value={query} onChange={event=>setQuery(event.currentTarget.value)}/>
      <label htmlFor={id+'-candidate'}>{t('Comparison player')}</label>
      <select id={id+'-candidate'} value={chosen?String(chosen.uid):''} disabled={search.loading||!!search.error}
        onChange={event=>setChosen(options.find(option=>String(option.uid)===event.currentTarget.value)??null)}>
        <option value="">{t('Choose a comparison player')}</option>
        {chosen&&!options.some(option=>option.uid===chosen.uid)&&<option value={chosen.uid}>{chosen.name} · {chosen.uid}</option>}
        {options.map(option=><option key={option.uid} value={option.uid}>{option.name}{option.club?' · '+option.club:''} · {option.uid}</option>)}
      </select>
      {club&&<label className="native-comparison-scope"><input type="checkbox" checked={clubOnly} onChange={event=>setClubOnly(event.currentTarget.checked)}/> {t('Filter by managed club')}</label>}
      <small>{t('Showing up to 30 matching players from the active native save.')}</small>
    </div>
    {search.loading&&<p role="status">{t('Loading identity page…')}</p>}
    {search.error&&<div><p role="alert">{t(search.error)}</p><Button onClick={search.retry}>{t('Retry')}</Button></div>}
    {!search.loading&&!search.error&&!options.length&&<p>{t('No matching comparison players.')}</p>}
    {candidate.loading&&<p role="status">{t('Loading native profile…')}</p>}
    {candidate.error&&<div><p role="alert">{t(candidate.error)}</p><Button onClick={candidate.retry}>{t('Retry')}</Button></div>}
    {chosen&&candidate.data&&<PlayerComparisonResults key={chosen.uid} primary={comparisonPlayer(primary)} other={candidate.data}
      section={section} onSection={setSection} roles={roles.data}
      roleStatus={roles.error?<div><p role="alert">{t(roles.error)}</p><Button onClick={roles.retry}>{t('Retry')}</Button></div>:<p role="status">{t('Loading native role analysis…')}</p>}
      missingAttributes="These two players have no matching observed attributes."/>}
  </Surface>;
}
