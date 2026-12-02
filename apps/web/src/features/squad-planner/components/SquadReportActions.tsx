import { memo } from 'react';
import { useTranslation } from 'react-i18next';
import {
  createSquadPlansCsv, squadReportFilename,
  type SquadReportSource, type SquadPlanKey, type SquadSolution
} from '@managerhub/domain';
import { Button, Icon } from '@managerhub/ui';
import { useReportExport } from '../../../useReportExport';

interface Props {
  readonly dataset: SquadReportSource;
  readonly solutions: Readonly<Record<SquadPlanKey, SquadSolution>>;
}

/** Deliberate user download: no server, original save or hidden CA/PA exposed. */
function SquadReportActions({ dataset, solutions }: Props) {
  const { t } = useTranslation();
  const {exporting, exportError, exportNotice, exportReport} = useReportExport('Could not create this report. Your squad plans are unchanged.', dataset);
  const exportCsv = () => void exportReport(() => createSquadPlansCsv(dataset, solutions), squadReportFilename(dataset.fileName));

  return <div className="squad-report-actions">
    <div>
      <strong>{t('Download your lineup report')}</strong>
      <p>{t('Includes both plans, provisional role-fit scores and missing positions; never actual CA/PA or edited game data.')}</p>
    </div>
    <Button variant="quiet" disabled={exporting} onClick={exportCsv}><Icon name="download" size={15}/>{t('Export both plans as CSV')}</Button>
    {exportError && <p role="alert">{t(exportError)}</p>}
    {exportNotice && <p role="status">{t(exportNotice)}</p>}
  </div>;
}

export default memo(SquadReportActions);
