import { useTranslation } from 'react-i18next';
import type { WorkspaceKey } from '@managerhub/domain';
import { Button, Icon, SectionHeading, Status, Surface } from '@managerhub/ui';
import type { NativeSourceSelection } from '../native-desktop/native-contract';

export default function NativeCareerOverview({selection,go}: {
  selection: NativeSourceSelection; go: (key: WorkspaceKey) => void;
}) {
  const {t,i18n} = useTranslation();
  const {source,context,draft} = selection;
  const club = context.managedClub;
  const counts = source.database.counts;
  const scope = club ? club.name || String(club.uid) : t('All clubs');
  const number = (value:number) => value.toLocaleString(i18n.language);
  return <div className="view-flow native-career-overview">
    <div className="page-title">
      <span className="mh-eyebrow">{t('Native save session')}</span>
      <h1>{t('Career overview')}</h1>
      <p>{t('Continue working from the same open save. No additional import or decode is needed.')}</p>
    </div>
    <div className="overview-resume__grid">
      <Surface className="overview-resume__current">
        <div className="overview-resume__head">
          <strong>{t('Active career')}</strong>
          <Status tone="positive">{t('Decoded save active')}</Status>
        </div>
        <strong className="overview-resume__name" title={source.fileName}>{source.fileName}</strong>
        <dl className="native-career-facts">
          <dt>{t('Game build')}</dt><dd>{source.summary?.gameVersion || t('Unknown build')}</dd>
          <dt>{t('Game date')}</dt><dd>{source.summary?.gameDate ?? source.database.headerGameDate ?? t('Unknown')}</dd>
          <dt>{t('Managed club')}</dt><dd>{scope}</dd>
          <dt>{t('Players in current scope')}</dt><dd>{number(club?.playerCount ?? counts.players)}</dd>
          <dt>{t('Display mode')}</dt><dd>{t(context.mode==='editor'?'Editor mode':'Realism mode')}</dd>
          {draft && <><dt>{t('Draft changes')}</dt><dd>{t('Native draft fields: {{count}}',{count:draft.changedFields})}</dd></>}
        </dl>
        <p className="overview-resume__note">{t('Source file unchanged. Native writing is disabled.')}</p>
      </Surface>
      <Surface className="overview-resume__saved">
        <div className="overview-resume__head"><strong>{t('Continue where you left off')}</strong></div>
        <ul className="overview-resume__list">
          <li><div className="overview-resume__item"><strong>{t('Player Lab')}</strong>
            <small>{t('Inspect visible attributes and source-labeled heuristic role fit.')}</small></div>
            <Button onClick={()=>go('players')}>{t('Open Player Lab')} <Icon name="arrow" size={14}/></Button>
          </li>
          <li><div className="overview-resume__item"><strong>{t('Squad Planner')}</strong>
            <small>{t('Create, save, compare and export Plan A/B without changing your game save.')}</small></div>
            <Button variant="primary" onClick={()=>go('squad')}>{t('Continue in Squad Planner')} <Icon name="arrow" size={14}/></Button>
          </li>
          <li><div className="overview-resume__item"><strong>{t('Save Library')}</strong>
            <small>{t('Browse clubs, staff and other indexed identities from this save.')}</small></div>
            <Button onClick={()=>go('saves')}>{t('Browse indexed identities')}</Button>
          </li>
          {context.mode==='editor' && <li><div className="overview-resume__item"><strong>{t('Classic Editor')}</strong>
            <small>{t('Use the shared native browser to stage Editor drafts. Native writing is disabled.')}</small></div>
            <Button onClick={()=>go('editor')}>{t('Open Classic Editor')}</Button>
          </li>}
        </ul>
      </Surface>
    </div>
    <SectionHeading eyebrow={t('Active career')} title={t('Indexed records in the entire save')}/>
    <div className="headline-stats native-career-stats" aria-label={t('Indexed records in the entire save')}>
      {([{label:'Players',value:counts.players},{label:'Staff',value:counts.staff},{label:'Clubs',value:counts.clubs}] as const).map(item=>
        <Surface className="stat-card" key={item.label}><span className="stat-label">{t(item.label)}</span>
          <div className="stat-value">{number(item.value)}</div><span className="stat-sub">{t('Native index · Entire save')}</span>
        </Surface>)}
    </div>
    <div className="coverage-note"><Icon name="shield" size={16}/><p>{t('Counts come from the active native index, not previously saved player exports or estimated season results.')}</p></div>
  </div>;
}
