import {useEffect,useState} from 'react';
import type {NativeSourceSelection} from './native-contract';
import type {ScoutRequest,ScoutResults} from './native-scout-contract';
import {nativeSelection,nativeSelectionError,retryNativeRead} from './native-transport';

/** Revision and exact request bound. Never display a previous scenario after a context change. */
export function useNativeScout<K extends ScoutRequest['kind']>(selected:NativeSourceSelection|undefined,request:Extract<ScoutRequest,{kind:K}>|null){
  const key=selected&&request?JSON.stringify([selected.id,request]):null;
  const [loaded,setLoaded]=useState<{key:string;data:ScoutResults[K]|null;error:string|null}|null>(null);
  const [attempt,setAttempt]=useState(0);
  useEffect(()=>{
    if(!key||!selected)return;
    let current=true;
    const timer=setTimeout(()=>{
      const req=(JSON.parse(key) as [string,Extract<ScoutRequest,{kind:K}>])[1];
      void retryNativeRead(()=>nativeSelection.scout<K>(selected,req),()=>current)
        .then(data=>{if(current)setLoaded({key,data,error:null});})
        .catch(error=>{if(current)setLoaded({key,data:null,error:nativeSelectionError(error)});});
    },80);
    return()=>{current=false;clearTimeout(timer);};
  },[key,selected,attempt]);
  const active=loaded?.key===key?loaded:null;
  return {data:active?.data??null,error:active?.error??null,loading:!!key&&!active,retry:()=>{setLoaded(null);setAttempt(n=>n+1);}};
}
