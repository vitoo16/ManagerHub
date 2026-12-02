import { artifactPayloadLimit, type UserArtifactKind } from '@managerhub/domain/user-artifact-archive';
import { invoke } from '@tauri-apps/api/core';
import type { NativeSourceSelection } from './native-contract';
import { retryNativeRead } from './native-transport';

export type NativeArtifactKind = Exclude<UserArtifactKind, 'development_library'>;

function boundedRaw(value: unknown, kind: NativeArtifactKind): string {
  if(typeof value!=='string'||!value.length||value.length>artifactPayloadLimit(kind)||new TextEncoder().encode(value).length>artifactPayloadLimit(kind))throw new Error('invalid_native_artifact');
  return value;
}

export async function saveNativeArtifact(selected:NativeSourceSelection,kind:NativeArtifactKind,raw:string,current:()=>boolean,importOnly=false) {
  if(!current())throw new Error('stale_selection');
  // The host returns busy only before taking the session lock; never retry an ambiguous I/O error.
  const bounded=boundedRaw(raw,kind);
  await retryNativeRead(()=>invoke<void>('write_native_artifact',{id:selected.id,kind,raw:bounded,importOnly}),current);
}

export async function forgetNativeArtifact(selected:NativeSourceSelection,kind:NativeArtifactKind,current:()=>boolean) {
  if(!current())throw new Error('stale_selection');
  await retryNativeRead(()=>invoke<void>('forget_native_artifact',{id:selected.id,kind}),current);
}

/** Explicit Restore may offer an older record in this same origin. Never import
 * implicitly, overwrite native data, or remove the legacy source. */
export async function restoreNativeArtifact<T>(selected:NativeSourceSelection,kind:NativeArtifactKind,legacyKey:string,
  validate:(raw:string)=>T,current:()=>boolean,confirmImport:()=>boolean):Promise<T|null> {
  const raw=await retryNativeRead(()=>invoke<unknown>('read_native_artifact',{id:selected.id,kind}),current);
  if(!current())throw new Error('stale_selection');
  if(raw!==null)return validate(boundedRaw(raw,kind));
  const legacy=localStorage.getItem(legacyKey);
  if(legacy===null)return null;
  const record=validate(boundedRaw(legacy,kind));
  if(!confirmImport())throw 'legacy_import_declined';
  await saveNativeArtifact(selected,kind,legacy,current,true);
  if(!current())throw new Error('stale_selection');
  return record;
}

export const LEGACY_ARTIFACT_CONFIRM = 'A previous browser record exists for this exact source. Copy it to native device storage? The old record stays unchanged.';

export function artifactRestoreNotice(error:unknown,fallback:string):string {
  if(error==='legacy_import_declined')return 'Previous browser data was not imported. Your current selections are unchanged.';
  if(error==='storage_conflict')return 'A device record already exists. Restore it again; the previous browser data is unchanged.';
  return fallback;
}
