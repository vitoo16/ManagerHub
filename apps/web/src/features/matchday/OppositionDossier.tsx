import { useDeferredValue, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { optimizeSquad, type FormationId } from '@managerhub/domain';
import { saveDatabaseToPlayerDataset, type DecodedSaveDatabase } from '@managerhub/domain/fm2013-offline';
import LineupResults from '../squad-planner/components/LineupResults';
import PositionCoverageTable from '../squad-planner/components/PositionCoverageTable';

export function OppositionDossier({ database, clubUid, formation }: { readonly database: DecodedSaveDatabase | null; readonly clubUid: number | null; readonly formation: FormationId }) {
  const { t } = useTranslation();
  const [query, setQuery] = useState('');
  const [opponentUid, setOpponentUid] = useState<number | null>(null);
  const term = useDeferredValue(query.trim().toLocaleLowerCase());
  const candidates = useMemo(() => {
    if (!database || clubUid === null || term.length < 2) return [];
    const matches = [];
    for (const club of database.clubs) {
      if (club.uid === clubUid || club.playerCount === 0 || ![club.fullName, club.shortName].some(name => name?.toLocaleLowerCase().includes(term))) continue;
      matches.push(club);
      if (matches.length >= 24) break;
    }
    return matches;
  }, [database, clubUid, term]);
  const opponent = useMemo(() => database?.clubs.find(club => club.uid === opponentUid && club.uid !== clubUid) ?? null, [database, opponentUid, clubUid]);
  const dataset = useMemo(() => database && opponent ? saveDatabaseToPlayerDataset(database, 'realism', { clubUid: opponent.uid }) : null, [database, opponent]);
  const modeled = useMemo(() => dataset ? optimizeSquad(dataset.players, formation) : null, [dataset, formation]);
  if (!database || clubUid === null) return <p role="status">{t('Select one club in an active FM2013 save to explore an opponent roster.')}</p>;
  return <div className="editor-section">
    <h3>{t('Opposition dossier')}</h3>
    <p className="module-disclaimer">{t('Explore visible players in the same save. The selected formation is a hypothetical opponent XI, not observed opponent tactics or match events.')}</p>
    <div className="editor-field-grid">
      <label className="editor-field"><span>{t('Find opponent club')}</span><input value={query} onChange={event => { setQuery(event.target.value); setOpponentUid(null); }}/></label>
      <label className="editor-field"><span>{t('Opponent club')}</span><select disabled={term !== query.trim().toLocaleLowerCase()} value={opponentUid ?? ''} onChange={event => setOpponentUid(event.target.value ? Number(event.target.value) : null)}>
        <option value="">{t('Choose club')}</option>{candidates.map(club => <option key={club.uid} value={club.uid}>{club.fullName}</option>)}
      </select></label>
    </div>
    {term.length >= 2 && !candidates.length && <p role="status">{t('No matching opponent clubs.')}</p>}
    {opponent && dataset && modeled && <>
      <p><strong>{opponent.fullName}</strong> · {dataset.players.length} {t('players')} · {formation}</p>
      <LineupResults solution={modeled}/><PositionCoverageTable solution={modeled}/>
    </>}
  </div>;
}
