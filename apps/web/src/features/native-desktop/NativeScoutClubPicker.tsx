import {useEffect,useState} from 'react';
import {Button} from '@managerhub/ui';
import {useTranslation} from 'react-i18next';
import {DEFAULT_NATIVE_QUERY,type NativeIdentityPage,type NativeSourceSelection} from './native-contract';
import {nativeSelection,nativeSelectionError,retryNativeRead} from './native-transport';
export default function NativeScoutClubPicker({selected,clubUid,onChange,enabled}:{
  selected:NativeSourceSelection;clubUid:number|null;onChange:(uid:number|null)=>void;enabled:boolean;
}){
  const {t}=useTranslation();
  const [search,setSearch]=useState('');
  const [term,setTerm]=useState('');
  const [offset,setOffset]=useState(0);
  const [page,setPage]=useState<NativeIdentityPage|null>(null);
  const [error,setError]=useState<string|null>(null);
  const [attempt,setAttempt]=useState(0);
  const [chosen,setChosen]=useState<{uid:number;name:string}|null>(null);
  useEffect(()=>{
    if(!enabled)return;
    let current=true;
    void retryNativeRead(()=>nativeSelection.page(selected.id,'club',offset,50,{...DEFAULT_NATIVE_QUERY,search:term,sort:'name_asc'}),()=>current)
      .then(result=>{if(current){setPage(result);setError(null);}})
      .catch(error=>{if(current){setPage(null);setError(nativeSelectionError(error));}});
    return()=>{current=false;};
  },[selected.id,offset,term,enabled,attempt]);
  const active=page?.id===selected.id&&page.offset===offset&&page.query.search===term?page:null;
  const records=active?.records??[];
  const options=records.map(row=>({uid:row.uid,name:row.name??String(row.uid)}));
  if(clubUid!==null&&!options.some(row=>row.uid===clubUid))options.unshift({
    uid:clubUid,name:chosen?.uid===clubUid?chosen.name:selected.context.managedClub?.uid===clubUid?
      selected.context.managedClub.name??String(clubUid):String(clubUid)
  });
  return <div className="native-scout-club-picker">
    <label htmlFor="native-scout-club-search">{t('Search club name or UID')}
      <input id="native-scout-club-search" type="search" maxLength={128} value={search} onChange={e=>setSearch(e.target.value)}/>
    </label>
    <Button variant="quiet" onClick={()=>{setOffset(0);setTerm(search.trim());setError(null);setAttempt(n=>n+1);}}>{t('Search')}</Button>
    <label htmlFor="scout-club">{t('Observed club group')}
      <select id="scout-club" value={clubUid??''} onChange={e=>{
        const uid=e.target.value===''?null:Number(e.target.value);
        setChosen(options.find(row=>row.uid===uid)??null);onChange(uid);
      }}>
        <option value="">{t('Choose a club group')}</option>
        {options.map(row=><option key={row.uid} value={row.uid}>{row.name} · {row.uid}</option>)}
      </select>
    </label>
    <div className="native-save-selection__head">
      <Button variant="quiet" disabled={!offset} onClick={()=>setOffset(n=>Math.max(0,n-50))}>{t('Previous page')}</Button>
      <Button variant="quiet" disabled={!active||offset+50>=active.total} onClick={()=>setOffset(n=>n+50)}>{t('Next page')}</Button>
      {active&&<span>{t('Records {{first}}–{{last}} of {{total}}',{first:active.total?offset+1:0,last:offset+records.length,total:active.total})}</span>}
    </div>
    {error&&<p role="alert">{t(error)} <Button variant="quiet" onClick={()=>{setError(null);setAttempt(n=>n+1);}}>{t('Retry')}</Button></p>}
    {enabled&&!active&&!error&&<p role="status">{t('Loading identity page…')}</p>}
  </div>;
}
