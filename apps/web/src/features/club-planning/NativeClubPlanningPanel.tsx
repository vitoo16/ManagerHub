import { useId } from 'react';
import { useTranslation } from 'react-i18next';
import { SectionTabs, Surface } from '@managerhub/ui';
import type { FormationId } from '@managerhub/domain';
import type { NativeSourceSelection } from '../native-desktop/native-contract';
import { useVisitedTabs } from '../useVisitedTabs';
import { ContractRunway } from './ContractRunway';
import { TransferScenario } from './TransferScenario';
import '../../i18n/register-club-planning-i18n';
import '../save-session/save-session.css';
import './club-planning.css';

const SECTIONS = [
  { id:'contracts', label:'Contract runway & finances' },
  { id:'transfer', label:'Transfer what-if' }
] as const;
type Section = typeof SECTIONS[number]['id'];

export default function NativeClubPlanningPanel({selected,formation,visible}:{
  selected:NativeSourceSelection;formation:FormationId;visible:boolean;
}) {
  const {t}=useTranslation();
  const id=useId();
  const {section,visited,changeSection}=useVisitedTabs<Section>('contracts');
  const club=selected.context.managedClub;
  if(!club)return <Surface><p role="status">{t('Select one club in an active FM2013 save to plan contracts and finances.')}</p></Surface>;
  return <Surface className="editor-section club-planning-panel">
    <h3>{club.name}</h3>
    <p className="module-disclaimer">FM2013 · {selected.source.summary?.gameVersion??'—'} · {selected.source.summary?.gameDate??selected.source.database.headerGameDate??'—'} · {t('Current save and local drafts')}</p>
    <SectionTabs<Section> id={id} label={t('Club planning sections')} items={SECTIONS.map(item=>({...item,label:t(item.label)}))}
      active={section} onChange={changeSection}/>
    <div role="tabpanel" id={id+'-panel'} aria-labelledby={id+'-tab-'+section}>
      <div hidden={section!=='contracts'}><ContractRunway native={selected} visible={visible&&section==='contracts'}/></div>
      {visited.has('transfer')&&<div hidden={section!=='transfer'}><TransferScenario native={selected} visible={visible&&section==='transfer'} formation={formation}/></div>}
    </div>
  </Surface>;
}
