import { useMemo } from 'react';
import { useTranslation } from 'react-i18next';
import { summarizeManualMatchReviews, type WorkbenchRecord } from '@managerhub/domain';

export function MatchReviewSummary({ records }: { readonly records: readonly WorkbenchRecord<'review'>[] }) {
  const { t } = useTranslation();
  const summary = useMemo(() => summarizeManualMatchReviews(records.map(record => record.value)), [records]);
  return <div className="saved-workbench-summary">
    <h4>{t('Saved manual review summary')}</h4>
    <p className="module-disclaimer">{t('Includes manual observations stored for this source and plan, including older squad revisions. Repeated match dates and opponent names are excluded from score totals. This is not a verified season record.')}</p>
    <dl className="editor-profile-grid" aria-label={t('Saved manual review summary')}>
      <div><dt>{t('Review snapshots')}</dt><dd>{summary.snapshots}</dd></div>
      <div><dt>{t('Distinct date and opponent groups')}</dt><dd>{summary.distinctGroups}</dd></div>
      <div><dt>{t('Ambiguous repeated groups')}</dt><dd>{summary.ambiguous}</dd></div>
      <div><dt>{t('Groups missing score')}</dt><dd>{summary.missingScore}</dd></div>
      <div><dt>{t('Scored groups')}</dt><dd>{summary.scored}</dd></div>
      <div><dt>{t('Wins / draws / losses (manual)')}</dt><dd>{summary.scored ? [summary.wins, summary.draws, summary.losses].join(' / ') : '—'}</dd></div>
      <div><dt>{t('Goals for / against (manual)')}</dt><dd>{summary.scored ? summary.goalsFor + ' / ' + summary.goalsAgainst : '—'}</dd></div>
    </dl>
  </div>;
}
