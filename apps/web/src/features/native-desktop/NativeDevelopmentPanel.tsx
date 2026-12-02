import { useEffect, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '@managerhub/ui';
import type { PlayerExport } from '@managerhub/domain';
import type { DecodedSaveMode } from '@managerhub/domain/fm2013-offline';
import PlayerDevelopmentPanel from '../PlayerDevelopmentPanel';
import type { DevelopmentBackend } from '../development-view-model';
import type { NativePlayerRecord } from './native-person-contract';
import type { NativeDevelopmentSource } from './native-development-contract';
import { nativeDevelopmentStorage } from './native-development-storage';
import { nativeSelection, nativeSelectionError } from './native-transport';

export default function NativeDevelopmentPanel({id, mode, player}: { id: string; mode: DecodedSaveMode; player: NativePlayerRecord }) {
  const {t} = useTranslation();
  const [loaded, setLoaded] = useState<{source: NativeDevelopmentSource | null; error: string | null} | null>(null);
  const [attempt, setAttempt] = useState(0);
  const uid = player.identity.uid;
  useEffect(() => {
    let current = true;
    void nativeSelection.developmentSource(id, uid, mode).then(source => {
      if (current) setLoaded({source,error:null});
    }).catch(error => { if(current) setLoaded({source:null,error:nativeSelectionError(error)}); });
    return () => {current=false;};
  },[id,uid,mode,attempt]);
  const source = loaded?.source?.id === id && loaded.source.uid === uid && loaded.source.mode === mode ? loaded.source : null;
  const backend = useMemo<DevelopmentBackend | null>(() => source ? ({
    library: nativeDevelopmentStorage(source.id, source.uid),
    evaluate: async pair => (await nativeSelection.development(source,pair)).results,
    prioritize: async (scenario, points) => (await nativeSelection.development(source,{A:scenario,B:scenario},{scenario,points})).allocation
  }) : null,[source]);
  const working = useMemo<PlayerExport | null>(() => source ? ({
    id: `${source.sourceId.slice(0,12)}:${uid}`, nativeId:uid, source:'decoded_save', verification:'provisional',
    name:player.identity.name ?? player.fullName, age:player.calendarAge, position:player.positionSummary,
    club:player.clubName, nationality:player.primaryNationName, attributes:source.attributes, positions:source.positions,
    leftFoot:source.leftFoot, rightFoot:source.rightFoot,
    ...(source.ability ? {actualCa:source.ability.ca,potentialAbility:source.ability.pa,
      ...(source.draftCa ? {draftCa:true as const} : {}), ...(source.draftPa ? {draftPa:true as const} : {})} : {})
  }) : null,[source,player,uid]);
  if (loaded?.error) return <p role="alert">{t(loaded.error)} <Button variant="quiet" onClick={() => {setLoaded(null);setAttempt(n=>n+1);}}>{t('Retry')}</Button></p>;
  if(!source || !working || !backend) return <p role="status">{t('Calculating development scenario…')}</p>;
  return <div className="native-development-active">
    <PlayerDevelopmentPanel key={id} player={working} edition="FM2013" build={source.build} sourceId={source.sourceId}
      visibility={mode} backend={backend} nativeBudget={source.ability}/>
  </div>;
}
