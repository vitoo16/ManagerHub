import type {NativeSourceSelection} from './native-contract';
import type {MatchdayRequest,MatchdayRead,MatchdayResults} from './native-matchday-contract';
import {nativeSelection} from './native-transport';
import {useNativeRead} from './useNativeRead';

export function useNativeMatchday<K extends MatchdayRequest['kind']>(
  selected:NativeSourceSelection|undefined,read:MatchdayRead<K>|null
){
  return useNativeRead<MatchdayRead<K>,MatchdayResults[K]>(selected,read,nativeSelection.matchday<K>);
}
