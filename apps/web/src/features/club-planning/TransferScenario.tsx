import { useDeferredValue, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { compareTransferLineup, evaluateTransferAssumptions, PLANNING_HORIZONS,
  type FormationId, type PlayerExport, type TransferDecision } from '@managerhub/domain';
import { projectSavePlayer, type DecodedSaveClub, type DecodedSaveDatabase } from '@managerhub/domain/fm2013-offline';
import { Button } from '@managerhub/ui';
import { formatPounds, parsePlanningAmount } from './club-planning-format';
import type { NativeSourceSelection } from '../native-desktop/native-contract';
import { TRANSFER_SEARCH_LIMIT, type TransferCandidate } from '../native-desktop/native-club-planning-contract';
import { useNativeClubPlanning } from '../native-desktop/useNativeClubPlanning';
import NativeScoutStatus from '../native-desktop/NativeScoutStatus';
import { TransferScenarioResult } from './TransferScenarioResult';

const ACTIONS = {
  buy: 'Purchase', sell: 'Sell', renew: 'Renew contract', loan: 'Loan out', keep: 'Keep'
} as const satisfies Record<TransferDecision, string>;

type Props = {readonly formation: FormationId} & (
  {readonly database: DecodedSaveDatabase; readonly club: DecodedSaveClub; readonly roster: readonly PlayerExport[]} |
  {readonly native: NativeSourceSelection; readonly visible: boolean}
);

export function TransferScenario(props: Props) {
  const { formation } = props;
  const web = 'database' in props ? props : null;
  const native = 'native' in props ? props.native : undefined;
  const visible = 'visible' in props ? props.visible : true;
  const { t } = useTranslation();
  const [decision, setDecision] = useState<TransferDecision>('buy');
  const [query, setQuery] = useState('');
  const needle = query.trim().toLowerCase();
  const deferredQuery = useDeferredValue(needle);
  const [uid, setUid] = useState<number | null>(null);
  const [fee, setFee] = useState('');
  const [wage, setWage] = useState('');
  const [weeks, setWeeks] = useState<number>(52);
  const [previewed, setPreviewed] = useState(false);
  const webCandidates = useMemo(() => {
    if (!web || deferredQuery.length < 2) return [];
    const matches: TransferCandidate[] = [];
    for (const player of web.database.players) {
      const eligible = decision === 'buy' ? player.clubUid !== web.club.uid && !player.isLoanedIn :
        player.clubUid === web.club.uid && (decision === 'keep' || !player.isLoanedIn);
      if (!eligible || (!player.displayName.toLowerCase().includes(deferredQuery) && String(player.uid) !== deferredQuery)) continue;
      matches.push({uid:player.uid,displayName:player.displayName,clubUid:player.clubUid,clubName:player.clubName,
        wage:player.contract?.weeklyWageGbp ?? null,isLoanedIn:player.isLoanedIn});
      if (matches.length === TRANSFER_SEARCH_LIMIT) break;
    }
    return matches;
  }, [web?.database.players, deferredQuery, web?.club.uid, decision]);
  const search = useNativeClubPlanning<'search'>(native, visible && native?.context.managedClub &&
    [...deferredQuery].length >= 2 && [...deferredQuery].length <= 128 && deferredQuery === needle
    ? {kind:'search',decision,query:deferredQuery} : null);
  const candidates = deferredQuery !== needle ? [] : web ? webCandidates : search.data ?? [];
  const selection = candidates.find(player => player.uid === uid) ?? null;
  const webSelection = useMemo(() => web?.database.players.find(player => player.uid === uid) ?? null, [web?.database.players, uid]);
  const feeAmount = parsePlanningAmount(fee);
  const wageAmount = parsePlanningAmount(wage);
  const valid = (decision === 'keep' || !fee || (feeAmount !== null && feeAmount <= 1_500_000_000)) &&
    (decision === 'keep' || decision === 'sell' || !wage || (wageAmount !== null && wageAmount <= 10_000_000));
  const webFinancial = useMemo(() => previewed && web && webSelection && valid
    ? evaluateTransferAssumptions(web.club, webSelection, { decision, feeGbp: feeAmount, weeklyClubWageGbp: wageAmount, weeks })
    : null, [previewed, webSelection, valid, web?.club, decision, feeAmount, wageAmount, weeks]);
  const webLineup = useMemo(() => previewed && web && webSelection && webFinancial
    ? compareTransferLineup(web.roster, projectSavePlayer(webSelection, web.database.source, 'realism'), formation, decision)
    : null, [previewed, webSelection, webFinancial, web?.roster, web?.database.source, formation, decision]);
  const remote = useNativeClubPlanning<'transfer'>(native, visible && previewed && valid && selection
    ? {kind:'transfer',uid:selection.uid,formation,assumptions:{decision,feeGbp:feeAmount,weeklyClubWageGbp:wageAmount,weeks}} : null);
  const financial = webFinancial ?? remote.data?.financial;
  const lineup = webLineup ?? remote.data?.lineup;

  return <div className="editor-section">
    <h3>{t('Transfer what-if')}</h3>
    <p className="module-disclaimer">{t('Compare one hypothetical decision with keeping the current squad. Fees and wages are explicit assumptions; blank means unknown. No save edits.')}</p>
    <div className="editor-field-grid">
      <label className="editor-field"><span>{t('Decision')}</span><select value={decision} onChange={event => {
        setDecision(event.currentTarget.value as TransferDecision); setUid(null); setQuery(''); setFee(''); setWage(''); setPreviewed(false);
      }}>{Object.entries(ACTIONS).map(([value, label]) => <option key={value} value={value}>{t(label)}</option>)}</select></label>
      <label className="editor-field"><span>{t('Find transfer player')}</span><input value={query} maxLength={128}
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
    <NativeScoutStatus {...search} message="Searching native transfer players…"/>
    {selection && <p>{selection.displayName} · {selection.clubName ?? '—'} · {t('Weekly wage (£)')}: {formatPounds(selection.wage)}</p>}
    <div className="save-db-actions"><Button type="button" disabled={!selection || !valid} onClick={() => setPreviewed(true)}>{t('Evaluate transfer scenario')}</Button></div>
    {!valid && <p role="alert">{t('Enter whole numbers within the displayed ranges.')}</p>}
    <NativeScoutStatus {...remote} message="Calculating native club planning…"/>
    {previewed && financial && lineup && <TransferScenarioResult financial={financial} lineup={lineup}/>}
    {previewed && !search.loading && !search.error && !remote.loading && !remote.error && (!financial || !lineup) && <p role="status">{t('Scenario unavailable for this player and club.')}</p>}
  </div>;
}
