import { useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { buildYouthPipeline, type FormationId, type PlayerExport } from '@managerhub/domain';
import { Button } from '@managerhub/ui';
import { ReportPagination, reportPage } from '../ReportPagination';
import type { NativeSourceSelection } from '../native-desktop/native-contract';
import { YOUTH_PAGE_SIZE } from '../native-desktop/native-club-strategy-contract';
import { useNativeClubPlanning } from '../native-desktop/useNativeClubPlanning';
import NativeScoutStatus from '../native-desktop/NativeScoutStatus';

type Props = {readonly formation: FormationId; readonly onOpenPlayer?: (uid:number)=>void} &
  ({readonly roster: readonly PlayerExport[]} | {readonly native: NativeSourceSelection; readonly visible:boolean});

export function YouthPipeline(props: Props) {
  const {formation,onOpenPlayer}=props;
  const roster='roster' in props?props.roster:undefined;
  const native='native' in props?props.native:undefined;
  const visible='visible' in props?props.visible:true;
  const { t } = useTranslation();
  const [maxAge, setMaxAge] = useState(21);
  const [page, setPage] = useState(0);
  const web = useMemo(() => roster ? buildYouthPipeline(roster, formation, maxAge) : null, [roster, formation, maxAge]);
  const remote = useNativeClubPlanning<'youth'>(native,visible && native?.context.managedClub
    ? {kind:'youth',formation,maxAge,offset:page*YOUTH_PAGE_SIZE}:null);
  const pipeline=web??remote.data;
  const total=web?.rows.length??remote.data?.total??0;
  const range=reportPage(total,page,YOUTH_PAGE_SIZE);
  const rows=web?.rows.slice(range.start,range.end)??remote.data?.rows??[];
  return <div className="editor-section">
    <h3>{t('Youth pipeline')}</h3>
    <p className="module-disclaimer">{t('Observed age and current role fit only. Compare with the current model XI before planning promotion, loan or development. No predicted growth or minutes.')}</p>
    <label className="editor-field"><span>{t('Maximum age')}</span>
      <select value={maxAge} onChange={event => { setMaxAge(Number(event.currentTarget.value)); setPage(0); }}>
        {[18, 19, 20, 21, 22, 23].map(age => <option key={age}>{age}</option>)}
      </select>
    </label>
    <NativeScoutStatus {...remote} message="Calculating native club planning…"/>
    {pipeline && <><p>{t('Prospects')}: {total} · {t('Unknown age')}: {pipeline.unknownAge}</p>
    {rows.length === 0 ? <p role="status">{t('No matching prospects.')}</p> : <div className="editor-diff-wrap" tabIndex={0} role="region" aria-label={t('Youth pipeline')}>
      <table className="compare-table youth-pipeline-table" aria-label={t('Youth pipeline')}>
        <thead><tr><th scope="col">{t('Name')}</th><th scope="col">{t('Age')}</th><th scope="col">{t('Target role')}</th>
          <th scope="col">{t('Role fit')}</th><th scope="col">{t('Incumbent')}</th><th scope="col">{t('Role fit change')}</th>
          <th scope="col">{t('Contract expiry')}</th><th scope="col">{t('Development')}</th></tr></thead>
        <tbody>{rows.map(row => <tr key={row.id}>
          <th scope="row">{row.name}</th><td>{row.age}</td><td>{row.best ? `${row.best.slot.label} · ${t(row.best.roleTitle)}` : '—'}</td>
          <td>{row.best ? `${row.best.score}/100 · ${Math.round(row.best.coverage * 100)}%` : '—'}</td>
          <td>{row.startsInModel ? t('Starting eleven') : row.incumbent ?? '—'}</td><td>{row.fitGap ?? '—'}</td>
          <td>{row.contractExpiry ?? '—'}</td><td>{onOpenPlayer && row.uid !== null && <Button type="button"
            onClick={() => onOpenPlayer(row.uid!)}>{t('Open in Player Lab')}</Button>}</td>
        </tr>)}</tbody>
      </table>
    </div>}
    <ReportPagination label={t('Youth pipeline')} range={range} onChange={setPage}/></>}
  </div>;
}
