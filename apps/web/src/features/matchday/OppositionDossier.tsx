import { useDeferredValue, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { optimizeSquad, type FormationId } from '@managerhub/domain';
import { searchOpponentClubs } from '@managerhub/domain/matchday';
import type { NativeSourceSelection } from '../native-desktop/native-contract';
import { useNativeMatchday } from '../native-desktop/useNativeMatchday';
import NativeScoutStatus from '../native-desktop/NativeScoutStatus';
import { saveDatabaseToPlayerDataset, type DecodedSaveDatabase } from '@managerhub/domain/fm2013-offline';
import LineupResults from '../squad-planner/components/LineupResults';
import PositionCoverageTable from '../squad-planner/components/PositionCoverageTable';

type Props={readonly formation:FormationId}&
  ({readonly database:DecodedSaveDatabase|null;readonly clubUid:number|null}|{readonly native:NativeSourceSelection;readonly visible:boolean});
export function OppositionDossier(props:Props) {
  const {formation}=props;
  const database='database' in props?props.database:null;
  const native='native' in props?props.native:undefined;
  const clubUid='clubUid' in props?props.clubUid:native?.context.managedClub?.uid??null;
  const visible='visible' in props?props.visible:true;
  const {t}=useTranslation();
  const [query,setQuery]=useState('');
  const [opponentUid,setOpponentUid]=useState<number|null>(null);
  const term=useDeferredValue(query.trim().toLowerCase());
  const searchable=[...term].length>=2&&[...term].length<=128;
  const webCandidates=useMemo(()=>database&&clubUid!==null&&searchable?searchOpponentClubs(database.clubs,clubUid,term):[],[database,clubUid,searchable,term]);
  const search=useNativeMatchday<'opponent_search'>(native,visible&&native&&clubUid!==null&&searchable
    ?{request:{kind:'opponent_search',query:term},baseline:null}:null);
  const candidates=native?search.data??[]:webCandidates;
  const opponent=candidates.find(club=>club.uid===opponentUid)??null;
  const dataset=useMemo(()=>database&&opponent?saveDatabaseToPlayerDataset(database,'realism',{clubUid:opponent.uid}):null,[database,opponent?.uid]);
  const web=useMemo(()=>dataset?optimizeSquad(dataset.players,formation):null,[dataset,formation]);
  const remote=useNativeMatchday<'opponent'>(native,visible&&native&&opponent
    ?{request:{kind:'opponent',uid:opponent.uid,formation},baseline:null}:null);
  const modeled=web??remote.data?.solution;
  if((!database&&!native)||clubUid===null)return <p role="status">{t('Select one club in an active FM2013 save to explore an opponent roster.')}</p>;
  return <div className="editor-section">
    <h3>{t('Opposition dossier')}</h3>
    <p className="module-disclaimer">{t('Explore visible players in the same save. The selected formation is a hypothetical opponent XI, not observed opponent tactics or match events.')}</p>
    <div className="editor-field-grid">
      <label className="editor-field"><span>{t('Find opponent club')}</span><input maxLength={128} value={query} onChange={event=>{setQuery(event.target.value);setOpponentUid(null);}}/></label>
      <label className="editor-field"><span>{t('Opponent club')}</span><select disabled={term!==query.trim().toLowerCase()||search.loading} value={opponentUid??''} onChange={event=>setOpponentUid(event.target.value?Number(event.target.value):null)}>
        <option value="">{t('Choose club')}</option>{candidates.map(club=><option key={club.uid} value={club.uid}>{club.fullName}</option>)}
      </select></label>
    </div>
    <NativeScoutStatus {...search} message="Calculating native matchday report…"/>
    {searchable&&!search.loading&&!search.error&&!candidates.length&&<p role="status">{t('No matching opponent clubs.')}</p>}
    <NativeScoutStatus {...remote} message="Calculating native matchday report…"/>
    {opponent&&modeled&&<>
      <p><strong>{opponent.fullName}</strong> · {opponent.playerCount} {t('players')} · {formation}</p>
      <LineupResults solution={modeled}/><PositionCoverageTable solution={modeled}/>
    </>}
  </div>;
}
