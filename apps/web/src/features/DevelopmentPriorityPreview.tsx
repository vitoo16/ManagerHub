import { useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { ATTRIBUTE_LABELS, MAX_DEVELOPMENT_POINTS, planDevelopmentPriorities,
  type DevelopmentScenario, type PlayerExport } from '@managerhub/domain';
import { Button } from '@managerhub/ui';

interface Props {
  readonly player: PlayerExport;
  readonly edition: string | null;
  readonly build: string | null;
  readonly scenario: DevelopmentScenario;
  readonly onApply: (next: DevelopmentScenario) => void;
}

export function DevelopmentPriorityPreview({ player, edition, build, scenario, onApply }: Props) {
  const { t } = useTranslation();
  const [raw, setRaw] = useState('5');
  const [previewed, setPreviewed] = useState(false);
  const points = Number(raw);
  const valid = /^\d+$/u.test(raw) && points >= 1 && points <= MAX_DEVELOPMENT_POINTS;
  const plan = useMemo(() => previewed && valid
    ? planDevelopmentPriorities(player, edition, build, scenario, points)
    : null, [previewed, valid, player, edition, build, scenario, points]);
  return <div className="editor-section">
    <h3>{t('Prioritize hypothetical growth')}</h3>
    <p className="module-disclaimer">{t('One point means one attribute increment, not CA or a training prediction. Locked and unknown fields are excluded.')}</p>
    <label className="editor-field"><span>{t('Hypothetical attribute points')}</span>
      <input type="number" min={1} max={MAX_DEVELOPMENT_POINTS} value={raw}
        onChange={event => { setRaw(event.currentTarget.value); setPreviewed(false); }}/>
    </label>
    <div className="save-db-actions">
      <Button type="button" disabled={!valid} onClick={() => setPreviewed(true)}>{t('Preview priorities')}</Button>
    </div>
    {previewed && plan && <>
      <p role="status">{t('{{used}} points allocated; {{unused}} unused.', { used: plan.used, unused: plan.unused })}</p>
      {plan.changes.length > 0 && <div className="editor-diff-wrap">
        <table className="compare-table" aria-label={t('Priority preview')}>
          <thead><tr><th scope="col">{t('Attributes')}</th><th scope="col">{t('Before')}</th><th scope="col">{t('After')}</th></tr></thead>
          <tbody>{plan.changes.map(change => <tr key={change.key}><th scope="row">{t(ATTRIBUTE_LABELS[change.key])}</th>
            <td>{change.before}</td><td>{change.after}</td></tr>)}</tbody>
        </table>
      </div>}
      <div className="save-db-actions">
        <Button type="button" variant="quiet" onClick={() => setPreviewed(false)}>{t('Cancel')}</Button>
        <Button type="button" variant="primary" disabled={plan.used === 0}
          onClick={() => { onApply(plan.scenario); setPreviewed(false); }}>{t('Apply to scenario')}</Button>
      </div>
    </>}
  </div>;
}
