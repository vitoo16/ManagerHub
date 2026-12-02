import { memo, useDeferredValue, useEffect, useId, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { analyzeRoles, type PlayerDataset, type PlayerExport } from '@managerhub/domain';
import { Surface } from '@managerhub/ui';
import PlayerComparisonResults, { type CompareSection } from './PlayerComparisonResults';

function PlayerCompare({ primary, dataset }: { primary: PlayerExport; dataset: PlayerDataset }) {
  const { t } = useTranslation();
  const id = useId();
  const [section, setSection] = useState<CompareSection>('attributes');
  const [query, setQuery] = useState('');
  const [candidateId, setCandidateId] = useState(() => dataset.players.find(player => player.id !== primary.id)?.id ?? '');
  const deferredQuery = useDeferredValue(query);
  const searchIndex = useMemo(() => dataset.players.map(player => ({
    player, text: [player.name, player.club, player.position].map(value => value?.toLowerCase() ?? '').join(' ')
  })), [dataset.players]);
  const options = useMemo(() => {
    const matching: PlayerExport[] = [];
    const normalized = deferredQuery.trim().toLowerCase();
    for (const entry of searchIndex) {
      if (entry.player.id !== primary.id && entry.text.includes(normalized)) matching.push(entry.player);
      if (matching.length === 30) break;
    }
    return matching;
  }, [searchIndex, primary.id, deferredQuery]);
  const other = useMemo(() => dataset.players.find(player => player.id === candidateId && player.id !== primary.id) ?? null,
    [dataset.players, candidateId, primary.id]);
  const roles = useMemo(() => section === 'roles' && other ? {
    primary: analyzeRoles(primary), other: analyzeRoles(other)
  } : null, [section, primary, other]);

  useEffect(() => {
    if (!other) setCandidateId(dataset.players.find(player => player.id !== primary.id)?.id ?? '');
  }, [dataset.players, primary.id, other]);

  return <Surface className="scout-panel">
    <div className="scout-panel__title">{t('Head-to-head analysis')} <span>{t('Same import · Native attributes only')}</span></div>
    <p className="module-disclaimer">{t('Compare observed attributes and product-authored role-fit estimates. Game CA/PA, transfer value, actual positional familiarity and scouting certainty are not part of this comparison.')}</p>
    <div className="compare-selector">
      <label htmlFor={id + '-search'}>{t('Search comparison players')}</label>
      <input id={id + '-search'} placeholder={t('Type a player or club name…')} value={query} onChange={event => setQuery(event.currentTarget.value)}/>
      <label htmlFor={id + '-player'}>{t('Comparison player')}</label>
      <select id={id + '-player'} value={candidateId} disabled={query !== deferredQuery}
        onChange={event => setCandidateId(event.currentTarget.value)}>
        {other && !options.some(player => player.id === other.id) && <option value={other.id}>{other.name}</option>}
        {options.map(player => <option key={player.id} value={player.id}>{player.name}{player.club ? ' · ' + player.club : ''}</option>)}
      </select>
      <small>{t('Showing up to 30 matching players; identities exist only within this export.')}</small>
    </div>
    {other ? <PlayerComparisonResults key={other.id} primary={primary} other={other} section={section} onSection={setSection}
      roles={roles} missingAttributes="These two exports have no matching exact attributes. A numerical comparison would be misleading."/> : <p className="player-empty-chart">{t('Import at least two players to compare their attributes and role estimates.')}</p>}
  </Surface>;
}
export default memo(PlayerCompare);
