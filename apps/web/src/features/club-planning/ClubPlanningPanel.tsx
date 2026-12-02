import { useId } from 'react';
import { useFootballWorkbenchBinding } from '../useFootballWorkbenchBinding';
import { useVisitedTabs } from '../useVisitedTabs';
import { useTranslation } from 'react-i18next';
import type { DecodedSaveDatabase } from '@managerhub/domain/fm2013-offline';
import type { PlayerDataset, SquadPlanConfig, SquadPlanKey, SquadSolution } from '@managerhub/domain';
import { SectionTabs, Surface } from '@managerhub/ui';
import type { NativeSourceSelection } from '../native-desktop/native-contract';
import { ContractRunway } from './ContractRunway';
import { TransferScenario } from './TransferScenario';
import { YouthPipeline } from './YouthPipeline';
import { SuccessionPanel } from './SuccessionPanel';
import '../../i18n/register-club-planning-i18n';
import '../save-session/save-session.css';
import './club-planning.css';


const SECTIONS = [{ id: 'contracts', label: 'Contract runway & finances' }, { id: 'transfer', label: 'Transfer what-if' }, { id: 'youth', label: 'Youth pipeline' }, { id: 'succession', label: 'Succession and club strategy' }] as const;
type Section = typeof SECTIONS[number]['id'];
type Props = {
  readonly plan: SquadPlanConfig;
  readonly active: SquadPlanKey;
  readonly solution: SquadSolution | null;
  readonly onOpenPlayer?: (uid: number) => void;
} & ({
  readonly database: DecodedSaveDatabase | null;
  readonly clubUid: number | null;
  readonly dataset: PlayerDataset;
}|{readonly native:NativeSourceSelection;readonly visible:boolean});

export default function ClubPlanningPanel(props:Props) {
  const {plan,solution,onOpenPlayer}=props;
  const { t } = useTranslation();
  const id = useId();
  const { section, visited, changeSection } = useVisitedTabs<Section>('contracts');
  const web='database' in props?props:null;
  const native='native' in props?props.native:null;
  const binding=useFootballWorkbenchBinding(web?.dataset??null,plan,props.active,solution,native);
  const visible='visible' in props?props.visible:true;
  const club=web?.database?.clubs.find(item=>item.uid===web.clubUid);
  const clubName=native?.context.managedClub?.name??club?.fullName;
  if(!clubName)return <Surface><p role="status">{t('Select one club in an active FM2013 save to plan contracts and finances.')}</p></Surface>;
  const source=native
    ? ['FM2013',native.source.summary?.gameVersion??'—',native.source.summary?.gameDate??native.source.database.headerGameDate??'—']
    : [web?.database?.source.edition,web?.database?.source.build,web?.database?.source.gameDate??'—'];
  const active=(tab:Section)=>visible&&section===tab;
  return <Surface className="editor-section club-planning-panel">
    <h3>{clubName}</h3>
    <p className="module-disclaimer">{source.join(' · ')} · {t('Current save and local drafts')}</p>
    <SectionTabs<Section> id={id} label={t('Club planning sections')} items={SECTIONS.map(item => ({ ...item, label: t(item.label) }))}
      active={section} onChange={changeSection}/>
    <div role="tabpanel" id={id + '-panel'} aria-labelledby={id + '-tab-' + section}>
      <div hidden={section !== 'contracts'}>{native
        ? <ContractRunway native={native} visible={active('contracts')}/>
        : web?.database&&club&&<ContractRunway database={web.database} club={club}/>}</div>
      {visited.has('transfer') && <div hidden={section !== 'transfer'}>{native
        ? <TransferScenario native={native} visible={active('transfer')} formation={plan.formation}/>
        : web?.database&&club&&<TransferScenario database={web.database} club={club} roster={web.dataset.players} formation={plan.formation}/>}</div>}
      {visited.has('youth') && <div hidden={section !== 'youth'}>{native
        ? <YouthPipeline native={native} visible={active('youth')} formation={plan.formation} onOpenPlayer={onOpenPlayer}/>
        : web&&<YouthPipeline roster={web.dataset.players} formation={plan.formation} onOpenPlayer={onOpenPlayer}/>}</div>}
      {visited.has('succession') && <div hidden={section !== 'succession'}>{native
        ? <SuccessionPanel binding={binding??undefined} native={native} visible={active('succession')} plan={plan} solution={solution}/>
        : web&&binding&&<SuccessionPanel key={props.active+plan.formation+solution?.lineup.map(slot=>slot.playerId).join(',')} binding={binding} dataset={web.dataset} plan={plan} solution={solution}/>}</div>}
    </div>
  </Surface>;
}
