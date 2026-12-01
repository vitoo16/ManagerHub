import { createBoundScoutShortlist,parseBoundScoutShortlist,formatScoutShortlistCsv,ROLE_PROFILES } from '@managerhub/domain';
import type {NativeSourceSelection} from './native-contract';
import type {ScoutSummary} from './native-scout-contract';
import {nativeSelection} from './native-transport';

// Separate from browser export records during the persistent-store migration.
export const nativeScoutStorageKey=(selected:NativeSourceSelection)=>'mh.scout-shortlist-native.v1:'+selected.source.sha256;
export async function saveNativeScout(selected:NativeSourceSelection,ids:readonly string[]){
  await nativeSelection.scout<'shortlist'>(selected,{kind:'shortlist',ids});
  localStorage.setItem(nativeScoutStorageKey(selected),JSON.stringify(createBoundScoutShortlist(selected.source.sha256,ids)));
}
export async function restoreNativeScout(selected:NativeSourceSelection,raw:string){
  const saved=parseBoundScoutShortlist(raw,selected.source.sha256);
  await nativeSelection.scout<'shortlist'>(selected,{kind:'shortlist',ids:saved.playerIds});
  return saved;
}
export function nativeScoutCsv(selected:NativeSourceSelection,rows:readonly ScoutSummary[]){
  return formatScoutShortlistCsv(rows.map(({player,bestRole})=>({player,bestRole:bestRole?{...bestRole,title:ROLE_PROFILES.find(role=>role.id===bestRole.id)!.title}:null})),
    {kind:'decoded_save',edition:'FM2013',build:selected.source.summary?.gameVersion??'',mode:selected.context.mode});
}
