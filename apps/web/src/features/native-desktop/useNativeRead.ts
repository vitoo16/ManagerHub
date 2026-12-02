import {useEffect,useState} from 'react';
import type {NativeSourceSelection} from './native-contract';
import {nativeSelectionError,retryNativeRead} from './native-transport';

/** Revision and exact request bound. Never display previous data after a context
 * change, even while another native read is busy or the next read is debounced. */
export function useNativeRead<Request,Result>(
  selected:NativeSourceSelection|undefined,request:Request|null,load:(selected:NativeSourceSelection,request:Request)=>Promise<Result>
){
  const key=selected&&request?JSON.stringify([selected.id,request]):null;
  const [loaded,setLoaded]=useState<{key:string;data:Result|null;error:string|null}|null>(null);
  const [attempt,setAttempt]=useState(0);
  useEffect(()=>{
    if(!key||!selected)return;
    let current=true;
    const timer=setTimeout(()=>{
      const req=(JSON.parse(key) as [string,Request])[1];
      void retryNativeRead(()=>load(selected,req),()=>current)
        .then(data=>{if(current)setLoaded({key,data,error:null});})
        .catch(error=>{if(current)setLoaded({key,data:null,error:nativeSelectionError(error)});});
    },80);
    return()=>{current=false;clearTimeout(timer);};
  },[key,selected,attempt,load]);
  const active=loaded?.key===key?loaded:null;
  return {data:active?.data??null,error:active?.error??null,loading:!!key&&!active,retry:()=>{setLoaded(null);setAttempt(n=>n+1);}};
}
