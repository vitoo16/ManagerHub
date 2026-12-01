import { useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { buildClubContractRunway, PLANNING_HORIZONS } from '@managerhub/domain';
import type { DecodedSaveClub, DecodedSaveDatabase } from '@managerhub/domain/fm2013-offline';
import { ReportPagination, reportPage } from '../ReportPagination';
import type { NativeSourceSelection } from '../native-desktop/native-contract';
import { CONTRACT_PAGE_SIZE } from '../native-desktop/native-club-planning-contract';
import { useNativeClubPlanning } from '../native-desktop/useNativeClubPlanning';
import NativeScoutStatus from '../native-desktop/NativeScoutStatus';
import { formatPounds } from './club-planning-format';

type Props = {readonly database: DecodedSaveDatabase; readonly club: DecodedSaveClub} |
  {readonly native: NativeSourceSelection; readonly visible: boolean};

export function ContractRunway(props: Props) {
  const { t } = useTranslation();
  const [page, setPage] = useState(0);
  const [weeks, setWeeks] = useState<number>(52);
  const web = 'database' in props ? props : null;
  const native = 'native' in props ? props.native : undefined;
  const visible = 'visible' in props ? props.visible : true;
  const webReport = useMemo(() => web ? buildClubContractRunway(web.database.players, web.club.uid, web.database.source.gameDate) : null,
    [web?.database.players, web?.club.uid, web?.database.source.gameDate]);
  const range = reportPage(webReport?.rows.length ?? native?.context.managedClub?.playerCount ?? 0, page, CONTRACT_PAGE_SIZE);
  const remote = useNativeClubPlanning<'runway'>(native, visible && native?.context.managedClub
    ? {kind:'runway',offset:range.start,weeks} : null);
  const report = webReport ?? remote.data;
  const club = web?.club ?? remote.data?.finance;
  const rows = webReport?.rows.slice(range.start, range.end) ?? remote.data?.rows ?? [];
  const flatWageCost = web ? (web.club.weeklyWageBillGbp == null ? null : web.club.weeklyWageBillGbp * weeks) : remote.data?.flatWageCost;

  const cashFields = [
    ['Balance (£)', club?.balanceGbp], ['Transfer budget (£)', club?.transferBudgetGbp],
    ['Season transfer budget (£)', club?.transferBudgetSeasonGbp], ['Wage budget (£)', club?.weeklyWageBudgetGbp],
    ['Weekly wage bill (£)', club?.weeklyWageBillGbp], ['Known player wages per week', report?.knownWage]
  ] as const;
  return <div className="editor-section">
    <h3>{t('Contract runway & finances')}</h3>
    {report && <dl className="editor-profile-grid">
      {cashFields.map(([label, value]) => <div key={label}><dt>{t(label)}</dt><dd>{formatPounds(value)}</dd></div>)}
      <div><dt>{t('Wages missing')}</dt><dd>{report.missingWage}</dd></div>
      <div><dt>{t('Expiry dates missing')}</dt><dd>{report.missingExpiry}</dd></div>
      <div><dt>{t('Expiring within 365 days')}</dt><dd>{report.expiringWithinYear}</dd></div>
      <div><dt>{t('Expired contracts')}</dt><dd>{report.expired}</dd></div>
    </dl>}
    <label className="editor-field"><span>{t('Horizon (weeks)')}</span>
      <select value={weeks} onChange={event => setWeeks(Number(event.currentTarget.value))}>
        {PLANNING_HORIZONS.map(value => <option key={value}>{value}</option>)}
      </select>
    </label>
    <NativeScoutStatus {...remote} message="Calculating native club planning…"/>
    {report && <><div className="insight-line"><span>{t('Flat wage-bill scenario')}</span>
      <strong>{formatPounds(flatWageCost)}</strong></div>
    <p className="module-disclaimer">{t('Flat wages only, not a cash forecast. Known player wages are not the verified club wage bill; missing contracts and loan contributions remain unknown.')}</p>
    <div className="editor-diff-wrap" tabIndex={0} role="region" aria-label={t('Contract runway')}><table className="compare-table contract-runway-table" aria-label={t('Contract runway')}>
      <thead><tr><th scope="col">{t('Name')}</th><th scope="col">{t('Age')}</th><th scope="col">{t('Weekly wage (£)')}</th>
        <th scope="col">{t('Contract expiry')}</th><th scope="col">{t('Days remaining')}</th></tr></thead>
      <tbody>{rows.map(row => <tr key={row.uid}>
        <th scope="row">{row.name}{row.loanedIn ? ' · ' + t('Loaned in') : ''}</th><td>{row.age ?? '—'}</td>
        <td>{formatPounds(row.wage)}</td><td>{row.expiry ?? '—'}</td><td>{row.daysRemaining ?? '—'}</td>
      </tr>)}</tbody>
    </table></div></>}
    <ReportPagination label={t('Contract runway')} range={range} onChange={setPage}/>
  </div>;
}
