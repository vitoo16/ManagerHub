import { memo, useMemo } from 'react';
import { useTranslation } from 'react-i18next';
import { getAttributeInsights, type PlayerExport } from '@managerhub/domain';
import { AttributeValue, Surface } from '@managerhub/ui';
import PlayerAttributeSummary from './PlayerAttributeSummary';

function PlayerAttributeOverview({attributes,emptyMessage}: {
  readonly attributes:PlayerExport['attributes'];
  readonly emptyMessage:string;
}) {
  const {t}=useTranslation();
  const insights=useMemo(()=>getAttributeInsights({attributes}),[attributes]);
  return <div className="scout-grid">
    <Surface className="scout-panel">
      <div className="scout-panel__title">{t('Attribute profile')} <span>{t('Native 1–20 mean')}</span></div>
      <PlayerAttributeSummary attributes={attributes}/>
    </Surface>
    <Surface className="scout-panel">
      <div className="scout-panel__title">{t('Strengths & development areas')}</div>
      {insights.strongest.length? <div className="insight-columns">
        <div>
          <h3>{t('Highest observed attributes')}</h3>
          {insights.strongest.map(attribute=><div className="insight-line" key={attribute.key}>
            <span>{t(attribute.label)}</span><strong><AttributeValue value={attribute.value}/></strong>
          </div>)}
        </div>
        <div>
          <h3>{t('Lowest observed attributes')}</h3>
          {insights.weakest.map(attribute=><div className="insight-line" key={attribute.key}>
            <span>{t(attribute.label)}</span><strong><AttributeValue value={attribute.value}/></strong>
          </div>)}
        </div>
      </div>:<p className="module-disclaimer">{t(emptyMessage)}</p>}
      <div className="scout-note">{t('These are observed numerical extremes, not professional scouting verdicts. Role-specific demands and sample completeness matter.')}</div>
    </Surface>
  </div>;
}
export default memo(PlayerAttributeOverview);
