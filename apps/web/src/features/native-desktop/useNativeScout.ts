import type {NativeSourceSelection} from './native-contract';
import type {ScoutRequest,ScoutResults} from './native-scout-contract';
import {nativeSelection} from './native-transport';
import {useNativeRead} from './useNativeRead';

export function useNativeScout<K extends ScoutRequest['kind']>(selected:NativeSourceSelection|undefined,request:Extract<ScoutRequest,{kind:K}>|null){
  return useNativeRead<Extract<ScoutRequest,{kind:K}>,ScoutResults[K]>(selected,request,nativeSelection.scout<K>);
}
