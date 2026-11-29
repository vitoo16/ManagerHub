import { useId } from 'react';
import { useFootballWorkbenchBinding } from '../useFootballWorkbenchBinding';
import { useVisitedTabs } from '../useVisitedTabs';
import { useTranslation } from 'react-i18next';
import { SectionTabs, Surface } from '@managerhub/ui';
import type { PlayerDataset, SquadPlanConfig, SquadPlanKey, SquadSolution } from '@managerhub/domain';
import type { DecodedSaveDatabase } from '@managerhub/domain/fm2013-offline';
import { registerTranslationBundle } from '../../i18n';
import matchdayVi from '../../i18n/matchday-vi';
import { MatchdayContingency } from './MatchdayContingency';
import { LeadershipPanel } from './LeadershipPanel';
import { OppositionDossier } from './OppositionDossier';
import { TrainingFocusPanel } from './TrainingFocusPanel';
import { MatchReviewPanel } from './MatchReviewPanel';
import '../save-session/save-session.css';

registerTranslationBundle(matchdayVi);
const sections = [{ id: 'contingency', label: 'Plan C' }, { id: 'leadership', label: 'Leadership planning' }, { id: 'opposition', label: 'Opposition dossier' }, { id: 'training', label: 'Training focus' }, { id: 'review', label: 'Post-match review' }] as const;
type Section = typeof sections[number]['id'];

export default function MatchdayWorkspace({ dataset, plan, active, solution, database, onOpenPlayer }: {
  readonly dataset: PlayerDataset; readonly plan: SquadPlanConfig; readonly active: SquadPlanKey; readonly solution: SquadSolution | null; readonly database: DecodedSaveDatabase | null; readonly onOpenPlayer?: (uid: number) => void;
}) {
  const { t } = useTranslation();
  const id = useId();
  const binding = useFootballWorkbenchBinding(dataset, plan, active, solution);
  const { section, visited, changeSection } = useVisitedTabs<Section>('contingency');
  if (dataset.source === 'decoded_save' && dataset.clubFilterUid == null) return <Surface><p role="status">{t('Select one club to prepare a matchday plan.')}</p></Surface>;
  return <Surface className="editor-section">
    <h3>{t('Matchday Manager')}</h3>
    <SectionTabs<Section> id={id} label={t('Matchday sections')} items={sections.map(item => ({ ...item, label: t(item.label) }))} active={section} onChange={changeSection}/>
    <div role="tabpanel" id={id + '-panel'} aria-labelledby={id + '-tab-' + section}>
      <div hidden={section !== 'contingency'}><MatchdayContingency binding={binding} roster={dataset.players} plan={plan} solution={solution}/></div>
      {visited.has('leadership') && <div hidden={section !== 'leadership'}><LeadershipPanel binding={binding} roster={dataset.players} solution={solution}/></div>}
      {visited.has('opposition') && <div hidden={section !== 'opposition'}><OppositionDossier database={database} clubUid={dataset.clubFilterUid ?? null} formation={plan.formation}/></div>}
      {visited.has('training') && <div hidden={section !== 'training'}><TrainingFocusPanel binding={binding} roster={dataset.players} solution={solution} onOpenPlayer={onOpenPlayer}/></div>}
      {visited.has('review') && <div hidden={section !== 'review'}><MatchReviewPanel binding={binding} dataset={dataset} plan={plan} active={active} solution={solution}/></div>}
    </div>
  </Surface>;
}
