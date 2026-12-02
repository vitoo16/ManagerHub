import { invoke } from '@tauri-apps/api/core';
import type { DevelopmentRoleTarget, DevelopmentScenario, FormationId, SetPieceRoutine, SquadPlans, SquadSolution, TacticalScenario } from '@managerhub/domain';
import type { DecodedSaveMode } from '@managerhub/domain/fm2013-offline';

import { DEFAULT_NATIVE_QUERY, parseNativePage, parseNativeSelection, type NativeEntityKind, type NativeIdentityQuery, type NativeSourceSelection } from './native-contract';
import type { BatchRequest, DraftAction, DraftEntity, DraftInput } from './native-draft-contract';
export type { NativeSourceSelection } from './native-contract';

export const nativeSelection = {
  get: () => invoke<unknown>('selected_save').then(parseNativeSelection),
  pick: async (expectedSha256?: string) => {
    if (expectedSha256 !== undefined && !/^[a-f0-9]{64}$/.test(expectedSha256)) throw 'invalid_query';
    const value = await (expectedSha256 === undefined
      ? invoke<unknown>('pick_save')
      : invoke<unknown>('pick_save', { expectedSha256 }));
    const selection = parseNativeSelection(value);
    if (selection && expectedSha256 !== undefined && selection.source.sha256 !== expectedSha256) throw 'source_mismatch';
    return selection;
  },
  attachLanguage: (id: string) => invoke<unknown>('pick_language_db', { id }).then(parseNativeSelection),
  setContext: (id: string, mode: DecodedSaveMode, managedClubUid: number | null) =>
    invoke<unknown>('set_native_context', { id, mode, managedClubUid }).then(parseNativeSelection),
  page: (id: string, kind: NativeEntityKind, offset: number, limit: number, query: NativeIdentityQuery = DEFAULT_NATIVE_QUERY) =>
    invoke<unknown>('query_native_identities', { id, kind, offset, limit, query }).then(value => parseNativePage(value, id, kind, offset, limit, query)),
  people: async (id: string, kind: 'player' | 'staff', offset: number, limit: number, query: NativeIdentityQuery = DEFAULT_NATIVE_QUERY) => {
    const { parseNativePersonPage } = await import('./native-person-contract');
    return parseNativePersonPage(await invoke<unknown>('query_native_people', { id, kind, offset, limit, query }), id, kind, offset, limit, query);
  },
  roles: async (id: string, uid: number, target: DevelopmentRoleTarget | null = null) => {
    const { parseNativeRoleFits } = await import('./native-role-contract');
    return parseNativeRoleFits(await invoke<unknown>('query_native_role_fits', { id, uid, target }), id, uid, target);
  },
  detail: async (id: string, kind: NativeEntityKind, uid: number, mode: DecodedSaveMode = 'realism') => {
    const { parseNativeEntity } = await import('./native-entity-contract');
    return parseNativeEntity(await invoke<unknown>('query_native_detail', { id, kind, uid }), id, kind, uid, mode);
  },
  abilityBudget: async (id: string, uid: number, previewToken: string | null = null) => {
    const { parseNativeAbilityBudget } = await import('./native-ability-contract');
    return parseNativeAbilityBudget(await invoke<unknown>('query_native_ability_budget', { id, uid, previewToken }), id, uid, previewToken);
  },
  developmentSource: async (id: string, uid: number, mode: DecodedSaveMode) => {
    const { parseDevelopmentSource } = await import('./native-development-contract');
    return parseDevelopmentSource(await invoke<unknown>('query_native_development_source', { id, uid }), id, uid, mode);
  },
  development: async (source: import('./native-development-contract').NativeDevelopmentSource, pair: import('../development-view-model').DevelopmentPair,
    request: { scenario: DevelopmentScenario; points: number } | null = null) => {
    const { parseDevelopment } = await import('./native-development-contract');
    return parseDevelopment(await invoke<unknown>('query_native_development', { id: source.id, uid: source.uid, scenarios: [pair.A,pair.B], request }), source, pair, request);
  },
  matchday: async <K extends import('./native-matchday-contract').MatchdayRequest['kind']>(
    selected:NativeSourceSelection,read:import('./native-matchday-contract').MatchdayRead<K>
  )=>{
    const {parseNativeMatchday}=await import('./native-matchday-contract');
    return parseNativeMatchday<K>(await invoke<unknown>('query_native_matchday',{id:selected.id,request:read.request}),selected,read);
  },
  squad: async (selected: NativeSourceSelection, plans: SquadPlans) => {
    const { parseNativeSquad } = await import('./native-squad-contract');
    return parseNativeSquad(await invoke<unknown>('query_native_squad', { id:selected.id, plans:[plans.A,plans.B] }), selected, plans);
  },
  validateSquadPlans: async (selected: NativeSourceSelection, plans: SquadPlans) => {
    const { validateNativeSquadPlansResponse } = await import('./native-squad-contract');
    validateNativeSquadPlansResponse(await invoke<unknown>('validate_native_squad_plans', { id:selected.id, plans:[plans.A,plans.B] }), selected, plans);
  },
  tactical: async (selected: NativeSourceSelection, scenario: TacticalScenario, solution: SquadSolution) => {
    const { parseNativeTactical } = await import('./native-tactical-contract');
    const lineup = solution.complete ? Object.fromEntries(solution.lineup.map(item=>[item.slot.id,item.playerId])) : {};
    return parseNativeTactical(await invoke<unknown>('query_native_tactical', {id:selected.id,scenario,lineup}), selected, scenario, solution);
  },
  setPiece: async (selected: NativeSourceSelection, solution: SquadSolution, routine: SetPieceRoutine,
    preferences: Readonly<Record<string,string>>) => {
    const { parseNativeSetPiece } = await import('./native-set-piece-contract');
    const lineup = solution.complete ? Object.fromEntries(solution.lineup.map(item=>[item.slot.id,item.playerId])) : {};
    return parseNativeSetPiece(await invoke<unknown>('query_native_set_piece', {
      id:selected.id,formation:solution.formation,lineup,routine,preferences
    }), selected, solution, routine, preferences);
  },
  scout: async <K extends import('./native-scout-contract').ScoutRequest['kind']>(
    selected: NativeSourceSelection, request: Extract<import('./native-scout-contract').ScoutRequest,{kind:K}>
  ) => {
    const {parseNativeScout}=await import('./native-scout-contract');
    return parseNativeScout<K>(await invoke<unknown>('query_native_scout',{id:selected.id,request}),selected,request);
  },
  clubPlanning: async <K extends import('./native-club-planning-contract').ClubPlanningRequest['kind']>(
    selected: NativeSourceSelection, request: Extract<import('./native-club-planning-contract').ClubPlanningRequest,{kind:K}>
  ) => {
    const {parseNativeClubPlanning}=await import('./native-club-planning-contract');
    return parseNativeClubPlanning<K>(await invoke<unknown>('query_native_club_planning',{id:selected.id,request}),selected,request);
  },
  squadCandidates: async (selected: NativeSourceSelection, formation: FormationId, slotId: string | null, search: string) => {
    const { parseNativeSquadCandidates } = await import('./native-squad-contract');
    return parseNativeSquadCandidates(await invoke<unknown>('query_native_squad_candidates', { id:selected.id, formation, slotId, search }), selected, formation, slotId, search);
  },
  draftFields: async (id: string, kind: DraftEntity, uid: number) => {
    const { parseDraftFields } = await import('./native-draft-contract');
    return parseDraftFields(await invoke<unknown>('query_native_draft_fields', { id, kind, uid }), id, kind, uid);
  },
  draftChanges: async (id: string, offset: number, limit: number) => {
    const { parseDraftPage } = await import('./native-draft-contract');
    return parseDraftPage(await invoke<unknown>('query_native_draft_changes', { id, offset, limit }), id, offset, limit);
  },
  previewDraft: async (id: string, inputs: readonly DraftInput[]) => {
    const { parseDraftPreview } = await import('./native-draft-contract');
    return parseDraftPreview(await invoke<unknown>('preview_native_draft', { id, inputs }), id, inputs);
  },
  previewBatchDraft: async (id: string, request: BatchRequest) => {
    const { parseBatchPreview } = await import('./native-draft-contract');
    return parseBatchPreview(await invoke<unknown>('preview_native_batch_draft', { id, request }), id, request);
  },
  applyDraft: (id: string, token: string) => invoke<unknown>('apply_native_draft', { id, token }).then(parseNativeSelection),
  draftAction: (id: string, action: DraftAction) => invoke<unknown>('act_native_draft', { id, action }).then(parseNativeSelection),
  close: (id: string) => invoke<void>('close_selected', { id }),
  cancel: () => invoke<void>('cancel_selection')
};

/** Bounded retry for read-only queries contending with another native read. */
export async function retryNativeRead<T>(operation:()=>Promise<T>,current:()=>boolean):Promise<T>{
  for(let attempt=0;;attempt++){
    if(!current()) throw 'cancelled';
    try{return await operation();}
    catch(error){if(error!=='busy'||attempt>=8||!current())throw error;
      await new Promise(resolve=>setTimeout(resolve,150));}
  }
}

export function nativeSelectionError(error: unknown): string {
  if (error === 'editor_required') return 'Switch to Editor mode to manage drafts.';
  if (error === 'pending_drafts') return 'Discard native drafts before closing or opening another save.';
  if (error === 'stale_preview') return 'The draft preview expired. Preview again.';
  if (typeof error === 'object' && error !== null && 'draft' in error) {
    switch (error.draft) {
      case 'invalid_field':
      case 'unavailable': return 'This field is unavailable in the native source.';
      case 'invalid_value': return 'The draft value is outside the allowed range.';
      case 'conflicting_fields': return 'The transaction contains conflicting draft values.';
      case 'limit': return 'The native draft transaction limit was reached.';
      case 'invalid_capacity': return 'Seating capacity cannot exceed stadium capacity.';
    }
  }
  if (error === 'busy') return 'Another native file operation is in progress.';
  if (error === 'cancelled') return 'Native file selection was cancelled.';
  if (error === 'invalid_path') return 'Select a regular local .fm or .dat file without symbolic links.';
  if (error === 'source_mismatch') return 'The selected .fm does not match the saved SHA-256. Choose the original file.';
  if (error === 'source_changed') return 'The file changed during inspection. Select it again.';
  if (error === 'invalid_query') return 'The native record request is invalid.';
  if (error === 'stale_selection') return 'The selected file has changed. Reopen the selection.';
  if (typeof error === 'object' && error !== null && 'decode' in error) {
    switch (error.decode) {
      case 'size_limit_exceeded': return 'The file exceeds the native inspection size limit.';
      case 'invalid_signature':
      case 'unsupported_container': return 'This file is not a supported AFE v4 or FM2013 language database.';
      case 'unsupported_db_version': return 'This FM2013 database schema is not supported by the native reader.';
      case 'missing_game_db': return 'The save does not contain a game database.';
      case 'corrupt_directory':
      case 'corrupt_member':
      case 'corrupt_database':
      case 'tampered_checksum': return 'The file failed native structural validation.';
    }
  }
  return 'Native file inspection failed. Reopen the selection.';
}
