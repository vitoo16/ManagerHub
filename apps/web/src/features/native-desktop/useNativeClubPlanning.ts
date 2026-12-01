import type {NativeSourceSelection} from './native-contract';
import type {ClubPlanningRequest,ClubPlanningResults} from './native-club-planning-contract';
import {nativeSelection} from './native-transport';
import {useNativeRead} from './useNativeRead';

export function useNativeClubPlanning<K extends ClubPlanningRequest['kind']>(
  selected:NativeSourceSelection|undefined,request:Extract<ClubPlanningRequest,{kind:K}>|null
){
  return useNativeRead<Extract<ClubPlanningRequest,{kind:K}>,ClubPlanningResults[K]>(selected,request,nativeSelection.clubPlanning<K>);
}
