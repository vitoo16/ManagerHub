import { lazy, Suspense, useId, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { SectionTabs, Surface } from '@managerhub/ui';
import type { DecodedSaveMode } from '@managerhub/domain/fm2013-offline';
import type { NativePlayerRecord } from './native-person-contract';
import PlayerAttributeOverview from '../player-lab/components/PlayerAttributeOverview';
import '../../player-workspace.css';

const PlayerAttributeTable=lazy(()=>import('../PlayerAttributeTable'));
const SECTIONS=[{id:'summary',label:'Overview'},{id:'table',label:'Attribute table'}] as const;
type Section=typeof SECTIONS[number]['id'];

export default function NativeAttributeReport({attributes,mode}: {
  readonly attributes:NativePlayerRecord['attributes'];readonly mode:DecodedSaveMode;
}) {
  const {t}=useTranslation();
  const id=useId();
  const [section,setSection]=useState<Section>('summary');
  return <div className="native-attribute-report" role="region" aria-label={t('Native attribute report')}>
    <p className="module-disclaimer">{t('Observed 1–20 attributes from the selected native save. Only recognized exact values enter the summary.')}</p>
    {mode==='editor'&&<p className="module-disclaimer">{t('This report shows original source attributes, not staged Editor changes. Use the native draft editor to review changes.')}</p>}
    <SectionTabs<Section> id={id} label={t('Attribute report sections')}
      items={SECTIONS.map(item=>({...item,label:t(item.label)}))} active={section} onChange={setSection}/>
    <div role="tabpanel" id={id+'-panel'} aria-labelledby={id+'-tab-'+section}>
      {section==='summary'? <PlayerAttributeOverview attributes={attributes} emptyMessage="No exact public attributes are available in the selected profile."/>:
        <Surface className="scout-panel">
          <div className="scout-panel__title">{t('Observed player attributes')}</div>
          <Suspense fallback={<p role="status">{t('Loading…')}</p>}>
            <PlayerAttributeTable attributes={attributes} emptyMessage="No exact public attributes are available in the selected profile."/>
          </Suspense>
        </Surface>}
    </div>
  </div>;
}
