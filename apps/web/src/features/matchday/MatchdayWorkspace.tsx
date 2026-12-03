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
import '../club-planning/club-planning.css';
import './matchday.css';
import type { NativeSourceSelection } from '../native-desktop/native-contract';

registerTranslationBundle(matchdayVi);
const sections = [{ id: 'contingency', label: 'Plan C' }, { id: 'leadership', label: 'Leadership planning' }, { id: 'opposition', label: 'Opposition dossier' }, { id: 'training', label: 'Training focus' }, { id: 'review', label: 'Post-match review' }] as const;
type Section = typeof sections[number]['id'];

type Props={readonly plan:SquadPlanConfig;readonly active:SquadPlanKey;readonly solution:SquadSolution|null;readonly onOpenPlayer?:(uid:number)=>void}&
  ({readonly dataset:PlayerDataset;readonly database:DecodedSaveDatabase|null}|{readonly native:NativeSourceSelection;readonly visible:boolean});
export default function MatchdayWorkspace(props:Props) {
  const {plan,active,solution,onOpenPlayer}=props;
  const web='dataset' in props?props:null;
  const native='native' in props?props.native:null;
  const binding=useFootballWorkbenchBinding(web?.dataset??null,plan,active,solution,native);
  const visible='visible' in props?props.visible:true;
  const {t}=useTranslation();
  const id=useId();
  const {section,visited,changeSection}=useVisitedTabs<Section>('contingency');
  const displaySections=sections;
  const shown=(tab:Section)=>visible&&section===tab;
  if((native&&!native.context.managedClub)||(web?.dataset.source==='decoded_save'&&web.dataset.clubFilterUid==null))
    return <Surface><p role="status">{t('Select one club to prepare a matchday plan.')}</p></Surface>;
  return <Surface className="editor-section club-planning-panel matchday-panel">
    <h3>{t('Matchday Manager')} · {t('Plan')} {active}</h3>
    <SectionTabs<Section> id={id} label={t('Matchday sections')} items={displaySections.map(item=>({...item,label:t(item.label)}))} active={section} onChange={changeSection}/>
    <div role="tabpanel" id={id+'-panel'} aria-labelledby={id+'-tab-'+section}>
      <div hidden={section!=='contingency'}>{native?<MatchdayContingency binding={binding??undefined} native={native} visible={shown('contingency')} plan={plan} solution={solution}/>:web&&binding&&<MatchdayContingency binding={binding} roster={web.dataset.players} plan={plan} solution={solution}/>}</div>
      {visited.has('leadership')&&<div hidden={section!=='leadership'}>{native?<LeadershipPanel binding={binding??undefined} native={native} visible={shown('leadership')} plan={plan} solution={solution}/>:web&&binding&&<LeadershipPanel binding={binding} roster={web.dataset.players} solution={solution}/>}</div>}
      {visited.has('opposition')&&<div hidden={section!=='opposition'}>{native?<OppositionDossier native={native} visible={shown('opposition')} formation={plan.formation}/>:web&&<OppositionDossier database={web.database} clubUid={web.dataset.clubFilterUid??null} formation={plan.formation}/>}</div>}
      {visited.has('training')&&<div hidden={section!=='training'}>{native?<TrainingFocusPanel binding={binding??undefined} native={native} visible={shown('training')} plan={plan} solution={solution} onOpenPlayer={onOpenPlayer}/>:web&&binding&&<TrainingFocusPanel binding={binding} roster={web.dataset.players} solution={solution} onOpenPlayer={onOpenPlayer}/>}</div>}
      {visited.has('review')&&<div hidden={section!=='review'}>{native?<MatchReviewPanel binding={binding??undefined} native={native} visible={shown('review')} plan={plan} active={active} solution={solution}/>:web&&binding&&<MatchReviewPanel binding={binding} dataset={web.dataset} plan={plan} active={active} solution={solution}/>}</div>}
    </div>
  </Surface>;
}
