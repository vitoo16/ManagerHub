import { decodeSavedSquadPlans, makeSavedSquadPlansForDigest, nativeSaveScopeDigest, restoreSavedSquadPlansForDigest,
  type SquadPlanKey, type SquadPlans, type SquadPlanScope } from '@managerhub/domain';
import type { NativeSourceSelection } from './native-contract';
import { validPlayerId } from './native-squad-contract';
import { nativeSelection } from './native-transport';

const PREFIX = 'mh.squad-plans-native.v1:';
const digest = (selected:NativeSourceSelection) => nativeSaveScopeDigest(selected.source.sha256,selected.context.managedClub?.uid ?? null);
function scope(selected:NativeSourceSelection):SquadPlanScope {
  return {size:selected.context.managedClub?.playerCount ?? selected.source.database.counts.players,
    permits:id=>validPlayerId(id,selected)};
}
export async function saveNativeSquadPlans(selected:NativeSourceSelection,plans:SquadPlans,active:SquadPlanKey,current:()=>boolean) {
  const saved=makeSavedSquadPlansForDigest(await digest(selected),scope(selected),plans,active);
  await nativeSelection.validateSquadPlans(selected,saved.plans);
  if (!current()) throw new Error('stale_selection');
  localStorage.setItem(PREFIX+saved.datasetSha256,JSON.stringify(saved));
}
export async function restoreNativeSquadPlans(selected:NativeSourceSelection) {
  const binding=await digest(selected);
  const raw=localStorage.getItem(PREFIX+binding);
  if(raw===null)return null;
  const saved=restoreSavedSquadPlansForDigest(decodeSavedSquadPlans(raw),binding,scope(selected));
  await nativeSelection.validateSquadPlans(selected,saved.plans);
  return saved;
}
export async function forgetNativeSquadPlans(selected:NativeSourceSelection,current:()=>boolean) {
  const binding=await digest(selected);
  if(!current())throw new Error('stale_selection');
  localStorage.removeItem(PREFIX+binding);
}
