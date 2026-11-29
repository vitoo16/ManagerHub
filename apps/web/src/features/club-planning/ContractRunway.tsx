import { useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { buildClubContractRunway, PLANNING_HORIZONS } from '@managerhub/domain';
import type { DecodedSaveClub, DecodedSaveDatabase } from '@managerhub/domain/fm2013-offline';
import { ReportPagination, reportPage } from '../ReportPagination';
import { formatPounds } from './club-planning-format';

export function ContractRunway({ database, club }: {
  readonly database: DecodedSaveDatabase; readonly club: DecodedSaveClub;
}) {
  const { t } = useTranslation();
  const [page, setPage] = useState(0);
  const [weeks, setWeeks] = useState<number>(52);
  const report = useMemo(() => buildClubContractRunway(database.players, club.uid, database.source.gameDate),
    [database.players, club.uid, database.source.gameDate]);
  const range = reportPage(report.rows.length, page, 15);
  const cashFields = [
    ['Balance (£)', club.balanceGbp], ['Transfer budget (£)', club.transferBudgetGbp],
    ['Season transfer budget (£)', club.transferBudgetSeasonGbp], ['Wage budget (£)', club.weeklyWageBudgetGbp],
    ['Weekly wage bill (£)', club.weeklyWageBillGbp], ['Known player wages per week', report.knownWage]
  ] as const;
  return <div className="editor-section">
    <h3>{t('Contract runway & finances')}</h3>
    <dl className="editor-profile-grid">
      {cashFields.map(([label, value]) => <div key={label}><dt>{t(label)}</dt><dd>{formatPounds(value)}</dd></div>)}
      <div><dt>{t('Wages missing')}</dt><dd>{report.missingWage}</dd></div>
      <div><dt>{t('Expiry dates missing')}</dt><dd>{report.missingExpiry}</dd></div>
      <div><dt>{t('Expiring within 365 days')}</dt><dd>{report.expiringWithinYear}</dd></div>
      <div><dt>{t('Expired contracts')}</dt><dd>{report.expired}</dd></div>
    </dl>
    <label className="editor-field"><span>{t('Horizon (weeks)')}</span>
      <select value={weeks} onChange={event => setWeeks(Number(event.currentTarget.value))}>
        {PLANNING_HORIZONS.map(value => <option key={value}>{value}</option>)}
      </select>
    </label>
    <div className="insight-line"><span>{t('Flat wage-bill scenario')}</span>
      <strong>{formatPounds(club.weeklyWageBillGbp == null ? null : club.weeklyWageBillGbp * weeks)}</strong></div>
    <p className="module-disclaimer">{t('Flat wages only, not a cash forecast. Known player wages are not the verified club wage bill; missing contracts and loan contributions remain unknown.')}</p>
    <div className="editor-diff-wrap"><table className="compare-table" aria-label={t('Contract runway')}>
      <thead><tr><th scope="col">{t('Name')}</th><th scope="col">{t('Age')}</th><th scope="col">{t('Weekly wage (£)')}</th>
        <th scope="col">{t('Contract expiry')}</th><th scope="col">{t('Days remaining')}</th></tr></thead>
      <tbody>{report.rows.slice(range.start, range.end).map(row => <tr key={row.uid}>
        <th scope="row">{row.name}{row.loanedIn ? ' · ' + t('Loaned in') : ''}</th><td>{row.age ?? '—'}</td>
        <td>{formatPounds(row.wage)}</td><td>{row.expiry ?? '—'}</td><td>{row.daysRemaining ?? '—'}</td>
      </tr>)}</tbody>
    </table></div>
    <ReportPagination label={t('Contract runway')} range={range} onChange={setPage}/>
  </div>;
}
