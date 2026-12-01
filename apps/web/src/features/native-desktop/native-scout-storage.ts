import { createBoundScoutShortlist,parseBoundScoutShortlist,formatScoutShortlistCsv,ROLE_PROFILES } from '@managerhub/domain';
import type {NativeSourceSelection} from './native-contract';
import type {ScoutSummary} from './native-scout-contract';
import {forgetNativeArtifact,restoreNativeArtifact,saveNativeArtifact} from './native-artifact-storage';

// Separate from browser export records during the persistent-store migration.
export const nativeScoutStorageKey=(selected:NativeSourceSelection)=>'mh.scout-shortlist-native.v1:'+selected.source.sha256;
export function saveNativeScout(selected:NativeSourceSelection,ids:readonly string[],current:()=>boolean){
  return saveNativeArtifact(selected,'scout_shortlist',JSON.stringify(createBoundScoutShortlist(selected.source.sha256,ids)),current);
}
export function restoreNativeScout(selected:NativeSourceSelection,current:()=>boolean,confirmImport:()=>boolean){
  return restoreNativeArtifact(selected,'scout_shortlist',nativeScoutStorageKey(selected),
    raw=>parseBoundScoutShortlist(raw,selected.source.sha256),current,confirmImport);
}
export function forgetNativeScout(selected:NativeSourceSelection,current:()=>boolean){
  return forgetNativeArtifact(selected,'scout_shortlist',current);
}
export function nativeScoutCsv(selected:NativeSourceSelection,rows:readonly ScoutSummary[]){
  return formatScoutShortlistCsv(rows.map(({player,bestRole})=>({player,bestRole:bestRole?{...bestRole,title:ROLE_PROFILES.find(role=>role.id===bestRole.id)!.title}:null})),
    {kind:'decoded_save',edition:'FM2013',build:selected.source.summary?.gameVersion??'',mode:selected.context.mode});
}
