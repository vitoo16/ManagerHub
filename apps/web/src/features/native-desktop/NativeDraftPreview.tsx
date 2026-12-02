import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '@managerhub/ui';
import { draftFieldLabel } from '../save-session/draft-field-label';
import { ReportPagination, reportPage } from '../ReportPagination';
import type { BatchCounts, DraftPreview } from './native-draft-contract';

export function BatchSummary({ counts }: { readonly counts: BatchCounts }) {
  const { t } = useTranslation();
  return <p role="status">{t('{{matched}} matched · {{changed}} changes · {{unavailable}} unavailable · {{unchanged}} unchanged', { ...counts })}</p>;
}

export function NativeDraftPreview({ preview, busy, onApply }: {
  readonly preview: DraftPreview;
  readonly busy: boolean;
  readonly onApply: (token: string) => void;
}) {
  const { t } = useTranslation();
  const [page, setPage] = useState(0);
  const range = reportPage(preview.changes.length, page, 25);
  return <section aria-label={t('Native draft preview')}>
    {range.total ? <>
      <div className="native-save-selection__table"><table className="save-db-table">
        <thead><tr><th scope="col">{t('UID')}</th><th scope="col">{t('Draft field')}</th><th scope="col">{t('Source value')}</th><th scope="col">{t('Draft value')}</th><th scope="col">{t('Proposed value')}</th></tr></thead>
        <tbody>{preview.changes.slice(range.start, range.end).map(item => <tr key={JSON.stringify([item.kind, item.uid, item.field])}>
          <td>{item.uid}</td><th scope="row">{t(draftFieldLabel({ entityKind: item.kind, field: item.field }))}</th><td>{item.original}</td><td>{item.before}</td><td>{item.after}</td>
        </tr>)}</tbody>
      </table></div>
      <ReportPagination label={t('Mass edit preview page')} range={range} onChange={setPage}/>
      <Button variant="primary" disabled={busy} onClick={() => onApply(preview.token)}>{t('Apply native draft')}</Button>
    </> : <p>{t('No draft changes to apply.')}</p>}
  </section>;
}
