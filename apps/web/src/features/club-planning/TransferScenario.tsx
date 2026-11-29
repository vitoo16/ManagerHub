import { useDeferredValue, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { compareTransferLineup, evaluateTransferAssumptions, PLANNING_HORIZONS,
  type FormationId, type PlayerExport, type TransferDecision } from '@managerhub/domain';
import { projectSavePlayer, type DecodedSaveClub, type DecodedSaveDatabase } from '@managerhub/domain/fm2013-offline';
import { Button } from '@managerhub/ui';
import { formatPounds, parsePlanningAmount } from './club-planning-format';
import { TransferScenarioResult } from './TransferScenarioResult';

const ACTIONS = {
  buy: 'Purchase', sell: 'Sell', renew: 'Renew contract', loan: 'Loan out', keep: 'Keep'
} as const satisfies Record<TransferDecision, string>;

interface Props {
  readonly database: DecodedSaveDatabase; readonly club: DecodedSaveClub;
  readonly roster: readonly PlayerExport[]; readonly formation: FormationId;
}

export function TransferScenario({ database, club, roster, formation }: Props) {
  const { t } = useTranslation();
  const [decision, setDecision] = useState<TransferDecision>('buy');
  const [query, setQuery] = useState('');
  const deferredQuery = useDeferredValue(query.trim().toLocaleLowerCase());
  const [uid, setUid] = useState<number | null>(null);
  const [fee, setFee] = useState('');
  const [wage, setWage] = useState('');
  const [weeks, setWeeks] = useState<number>(52);
  const [previewed, setPreviewed] = useState(false);
  const selection = useMemo(() => database.players.find(player => player.uid === uid) ?? null, [database.players, uid]);
  const candidates = useMemo(() => {
    if (deferredQuery.length < 2) return [];
    const matches = [];
    for (const player of database.players) {
      const eligible = decision === 'buy' ? player.clubUid !== club.uid && !player.isLoanedIn :
        player.clubUid === club.uid && (decision === 'keep' || !player.isLoanedIn);
      if (!eligible || (!player.displayName.toLocaleLowerCase().includes(deferredQuery) && String(player.uid) !== deferredQuery)) continue;
      matches.push(player);
      if (matches.length === 24) break;
    }
    return matches;
  }, [database.players, deferredQuery, club.uid, decision]);
  const feeAmount = parsePlanningAmount(fee);
  const wageAmount = parsePlanningAmount(wage);
  const valid = (decision === 'keep' || !fee || (feeAmount !== null && feeAmount <= 1_500_000_000)) &&
    (decision === 'keep' || decision === 'sell' || !wage || (wageAmount !== null && wageAmount <= 10_000_000));
  const financial = useMemo(() => previewed && selection && valid
    ? evaluateTransferAssumptions(club, selection, { decision, feeGbp: feeAmount, weeklyClubWageGbp: wageAmount, weeks })
    : null, [previewed, selection, valid, club, decision, feeAmount, wageAmount, weeks]);
  const lineup = useMemo(() => previewed && selection && financial
    ? compareTransferLineup(roster, projectSavePlayer(selection, database.source, 'realism'), formation, decision)
    : null, [previewed, selection, financial, roster, database.source, formation, decision]);

  return <div className="editor-section">
    <h3>{t('Transfer what-if')}</h3>
    <p className="module-disclaimer">{t('Compare one hypothetical decision with keeping the current squad. Fees and wages are explicit assumptions; blank means unknown. No save edits.')}</p>
    <div className="editor-field-grid">
      <label className="editor-field"><span>{t('Decision')}</span><select value={decision} onChange={event => {
        setDecision(event.currentTarget.value as TransferDecision); setUid(null); setQuery(''); setFee(''); setWage(''); setPreviewed(false);
      }}>{Object.entries(ACTIONS).map(([value, label]) => <option key={value} value={value}>{t(label)}</option>)}</select></label>
      <label className="editor-field"><span>{t('Find transfer player')}</span><input value={query}
        onChange={event => { setQuery(event.currentTarget.value); setUid(null); setPreviewed(false); }}/></label>
      <label className="editor-field"><span>{t('Player')}</span><select value={uid ?? ''} onChange={event => {
        setUid(event.currentTarget.value === '' ? null : Number(event.currentTarget.value)); setPreviewed(false);
      }}>
        <option value="">{t('Choose player')}</option>
        {candidates.map(player => <option key={player.uid} value={player.uid}>{player.displayName} · #{player.uid}</option>)}
      </select></label>
      <label className="editor-field"><span>{t('Horizon (weeks)')}</span><select value={weeks}
        onChange={event => { setWeeks(Number(event.currentTarget.value)); setPreviewed(false); }}>
        {PLANNING_HORIZONS.map(value => <option key={value}>{value}</option>)}
      </select></label>
      {decision !== 'keep' && <label className="editor-field"><span>{t(decision === 'sell' || decision === 'loan' ? 'Fee received (£)' : 'Upfront cost (£)')}</span>
        <input type="number" min={0} max={1_500_000_000} value={fee} placeholder="—"
          onChange={event => { setFee(event.currentTarget.value); setPreviewed(false); }}/></label>}
      {decision !== 'sell' && decision !== 'keep' && <label className="editor-field"><span>{t('New weekly club wage (£)')}</span>
        <input type="number" min={0} max={10_000_000} value={wage} placeholder="—"
          onChange={event => { setWage(event.currentTarget.value); setPreviewed(false); }}/></label>}
    </div>
    {selection && <p>{selection.displayName} · {selection.clubName ?? '—'} · {t('Weekly wage (£)')}: {formatPounds(selection.contract?.weeklyWageGbp)}</p>}
    <div className="save-db-actions"><Button type="button" disabled={!selection || !valid} onClick={() => setPreviewed(true)}>{t('Evaluate transfer scenario')}</Button></div>
    {!valid && <p role="alert">{t('Enter whole numbers within the displayed ranges.')}</p>}
    {previewed && financial && lineup && <TransferScenarioResult financial={financial} lineup={lineup}/>}
    {previewed && (!financial || !lineup) && <p role="status">{t('Scenario unavailable for this player and club.')}</p>}
  </div>;
}
