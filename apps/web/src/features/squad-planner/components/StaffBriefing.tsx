import { useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { buildStaffBriefing, createStaffBriefingCsv, staffBriefingFilename, type PlayerDataset, type SquadPlanConfig, type SquadPlanKey, type SquadSolution, type TacticalScenario } from '@managerhub/domain';
import type { DecodedSaveDatabase } from '@managerhub/domain/fm2013-offline';
import { Button, Surface } from '@managerhub/ui';
import { downloadContent } from '../../../download-content';
import { formatPounds } from '../../club-planning/club-planning-format';
import { registerTranslationBundle } from '../../../i18n';
import briefingVi from '../../../i18n/staff-briefing-vi';
import '../../../i18n/register-club-planning-i18n';
import '../../save-session/save-session.css';

registerTranslationBundle(briefingVi);
const DESTINATIONS = { assistant: 'tactics', scout: 'coverage', development: 'planning', director: 'planning' } as const;
type Destination = typeof DESTINATIONS[keyof typeof DESTINATIONS];

export default function StaffBriefing({ dataset, plan, active, solution, scenario, database, onNavigate }: {
  readonly dataset: PlayerDataset; readonly plan: SquadPlanConfig; readonly active: SquadPlanKey;
  readonly solution: SquadSolution | null; readonly scenario: TacticalScenario; readonly database: DecodedSaveDatabase | null;
  readonly onNavigate: (section: Destination) => void;
}) {
  const { t } = useTranslation();
  const report = useMemo(() => buildStaffBriefing(dataset, plan, active, solution, scenario, database), [dataset, plan, active, solution, scenario, database]);
  const [error, setError] = useState(false);
  if (!report) return <Surface><p role="status">{t('Select one club in the active save for a staff briefing.')}</p></Surface>;
  return <Surface className="editor-section">
    <h3>{t('Staff briefing')}</h3>
    <p className="module-disclaimer">{t('Offline, deterministic staff perspectives from the current roster and plan. No external AI, native writes or predicted results.')}</p>
    <p>{report.clubName ?? report.fileName} · {report.edition ?? t('Player export')} {report.build ?? ''} · {report.gameDate ?? '—'} · {t('Plan')} {active} · {report.formation}</p>
    {report.sections.map(section => <section key={section.id} className="editor-section" aria-label={t(section.title)}>
      <h4>{t(section.title)}</h4>
      <dl className="editor-profile-grid">{section.metrics.map(metric => <div key={metric.label}><dt>{t(metric.label)}</dt>
        <dd>{metric.unit === 'GBP/week' ? formatPounds(typeof metric.value === 'number' ? metric.value : null) : metric.value ?? '—'}</dd></div>)}</dl>
      <p className="module-disclaimer">{t(section.limitation)}</p>
      {(section.id === 'assistant' || section.id === 'scout' || report.clubName !== null) &&
        <Button variant="quiet" type="button" onClick={() => onNavigate(DESTINATIONS[section.id])}>{t('Review supporting analysis')}</Button>}
    </section>)}
    <Button variant="quiet" type="button" onClick={() => {
      try { downloadContent(createStaffBriefingCsv(report), 'text/csv;charset=utf-8', staffBriefingFilename(report.fileName)); setError(false); }
      catch { setError(true); }
    }}>{t('Export staff briefing as CSV')}</Button>
    {error && <p role="alert">{t('Could not create this report. Your squad plans are unchanged.')}</p>}
  </Surface>;
}
