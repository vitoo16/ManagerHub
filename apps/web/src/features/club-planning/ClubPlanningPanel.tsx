import { useId } from 'react';
import { useFootballWorkbenchBinding } from '../useFootballWorkbenchBinding';
import { useVisitedTabs } from '../useVisitedTabs';
import { useTranslation } from 'react-i18next';
import type { DecodedSaveDatabase } from '@managerhub/domain/fm2013-offline';
import type { PlayerDataset, SquadPlanConfig, SquadPlanKey, SquadSolution } from '@managerhub/domain';
import { SectionTabs, Surface } from '@managerhub/ui';
import { ContractRunway } from './ContractRunway';
import { TransferScenario } from './TransferScenario';
import { YouthPipeline } from './YouthPipeline';
import { SuccessionPanel } from './SuccessionPanel';
import '../../i18n/register-club-planning-i18n';
import '../save-session/save-session.css';


const SECTIONS = [{ id: 'contracts', label: 'Contract runway & finances' }, { id: 'transfer', label: 'Transfer what-if' }, { id: 'youth', label: 'Youth pipeline' }, { id: 'succession', label: 'Succession and club strategy' }] as const;
type Section = typeof SECTIONS[number]['id'];
interface Props {
  readonly database: DecodedSaveDatabase | null;
  readonly clubUid: number | null;
  readonly dataset: PlayerDataset;
  readonly plan: SquadPlanConfig;
  readonly active: SquadPlanKey;
  readonly solution: SquadSolution | null;
  readonly onOpenPlayer?: (uid: number) => void;
}
export default function ClubPlanningPanel({ database, clubUid, dataset, plan, active, solution, onOpenPlayer }: Props) {
  const { t } = useTranslation();
  const id = useId();
  const binding = useFootballWorkbenchBinding(dataset, plan, active, solution);
  const { section, visited, changeSection } = useVisitedTabs<Section>('contracts');
  const club = database?.clubs.find(item => item.uid === clubUid);
  if (!club || !database) return <Surface><p role="status">{t('Select one club in an active FM2013 save to plan contracts and finances.')}</p></Surface>;
  return <Surface className="editor-section">
    <h3>{club.fullName}</h3>
    <p className="module-disclaimer">{database.source.edition} · {database.source.build} · {database.source.gameDate ?? '—'} · {t('Current save and local drafts')}</p>
    <SectionTabs<Section> id={id} label={t('Club planning sections')} items={SECTIONS.map(item => ({ ...item, label: t(item.label) }))}
      active={section} onChange={changeSection}/>
    <div role="tabpanel" id={id + '-panel'} aria-labelledby={id + '-tab-' + section}>
      <div hidden={section !== 'contracts'}><ContractRunway database={database} club={club}/></div>
      {visited.has('transfer') && <div hidden={section !== 'transfer'}><TransferScenario database={database} club={club} roster={dataset.players} formation={plan.formation}/></div>}
      {visited.has('youth') && <div hidden={section !== 'youth'}><YouthPipeline roster={dataset.players} formation={plan.formation} onOpenPlayer={onOpenPlayer}/></div>}
      {visited.has('succession') && <div hidden={section !== 'succession'}><SuccessionPanel key={active + plan.formation + solution?.lineup.map(slot => slot.playerId).join(',')} binding={binding} dataset={dataset} plan={plan} solution={solution}/></div>}
    </div>
  </Surface>;
}
