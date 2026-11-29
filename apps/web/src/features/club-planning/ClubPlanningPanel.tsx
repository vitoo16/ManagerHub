import { useId, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { DecodedSaveDatabase } from '@managerhub/domain/fm2013-offline';
import type { FormationId, PlayerExport } from '@managerhub/domain';
import { SectionTabs, Surface } from '@managerhub/ui';
import { ContractRunway } from './ContractRunway';
import { TransferScenario } from './TransferScenario';
import { YouthPipeline } from './YouthPipeline';
import { registerClubPlanningI18n } from '../../i18n/register-club-planning-i18n';
import '../save-session/save-session.css';

registerClubPlanningI18n();

const SECTIONS = [{ id: 'contracts', label: 'Contract runway & finances' }, { id: 'transfer', label: 'Transfer what-if' }, { id: 'youth', label: 'Youth pipeline' }] as const;
type Section = typeof SECTIONS[number]['id'];
interface Props {
  readonly database: DecodedSaveDatabase | null;
  readonly clubUid: number | null;
  readonly roster: readonly PlayerExport[];
  readonly formation: FormationId;
  readonly onOpenPlayer?: (uid: number) => void;
}
export default function ClubPlanningPanel({ database, clubUid, roster, formation, onOpenPlayer }: Props) {
  const { t } = useTranslation();
  const id = useId();
  const [section, setSection] = useState<Section>('contracts');
  const club = database?.clubs.find(item => item.uid === clubUid);
  if (!club || !database) return <Surface><p role="status">{t('Select one club in an active FM2013 save to plan contracts and finances.')}</p></Surface>;
  return <Surface className="editor-section">
    <h3>{club.fullName}</h3>
    <p className="module-disclaimer">{database.source.edition} · {database.source.build} · {database.source.gameDate ?? '—'} · {t('Current save and local drafts')}</p>
    <SectionTabs<Section> id={id} label={t('Club planning sections')} items={SECTIONS.map(item => ({ ...item, label: t(item.label) }))}
      active={section} onChange={setSection}/>
    <div role="tabpanel" id={id + '-panel'} aria-labelledby={id + '-tab-' + section}>
      {section === 'contracts' ? <ContractRunway database={database} club={club}/>
        : section === 'transfer' ? <TransferScenario database={database} club={club} roster={roster} formation={formation}/>
        : <YouthPipeline roster={roster} formation={formation} onOpenPlayer={onOpenPlayer}/>}
    </div>
  </Surface>;
}
