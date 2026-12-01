import { decodeSavedSquadPlans, makeSavedSquadPlansForDigest, nativeSaveScopeDigest, restoreSavedSquadPlansForDigest,
  type SquadPlanKey, type SquadPlans, type SquadPlanScope } from '@managerhub/domain';
import type { NativeSourceSelection } from './native-contract';
import { validPlayerId } from './native-squad-contract';
import {forgetNativeArtifact,restoreNativeArtifact,saveNativeArtifact} from './native-artifact-storage';

const PREFIX = 'mh.squad-plans-native.v1:';
const digest = (selected:NativeSourceSelection) => nativeSaveScopeDigest(selected.source.sha256,selected.context.managedClub?.uid ?? null);
function scope(selected:NativeSourceSelection):SquadPlanScope {
  return {size:selected.context.managedClub?.playerCount ?? selected.source.database.counts.players,
    permits:id=>validPlayerId(id,selected)};
}
export async function saveNativeSquadPlans(selected:NativeSourceSelection,plans:SquadPlans,active:SquadPlanKey,current:()=>boolean) {
  const saved=makeSavedSquadPlansForDigest(await digest(selected),scope(selected),plans,active);
  await saveNativeArtifact(selected,'squad_plans',JSON.stringify(saved),current);
}
export async function restoreNativeSquadPlans(selected:NativeSourceSelection,current:()=>boolean,confirmImport:()=>boolean) {
  const binding=await digest(selected);
  return restoreNativeArtifact(selected,'squad_plans',PREFIX+binding,
    raw=>restoreSavedSquadPlansForDigest(decodeSavedSquadPlans(raw),binding,scope(selected)),current,confirmImport);
}
export function forgetNativeSquadPlans(selected:NativeSourceSelection,current:()=>boolean) {
  return forgetNativeArtifact(selected,'squad_plans',current);
}
