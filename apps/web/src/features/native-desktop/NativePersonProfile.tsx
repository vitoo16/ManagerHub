import { useTranslation } from 'react-i18next';
import { AttributePropertyGroup } from '@managerhub/ui';
import { ATTRIBUTE_GROUPS, ATTRIBUTE_LABELS } from '@managerhub/domain/player-import';
import { HIDDEN_KEYS, PERSONALITY_KEYS, POSITION_KEYS } from '../player-attribute-fields';
import { STAFF_ATTR_KEYS } from '../save-session/staff-attribute-fields';
import { formatCurrencyGbp } from '../format-save-values';
import type { NativePersonDetail } from './native-person-contract';

export default function NativePersonProfile({ detail: active }: { readonly detail: NativePersonDetail }) {
  const { t } = useTranslation();
  const person = active.record;
  return <>
    <p>{t(active.mode === 'editor' ? 'Decoded Editor values are read-only; native writing is disabled.' : 'Public details only; CA/PA and private fields remain unavailable.')}</p>
    <dl className="native-save-selection__facts">
      <dt>{t('Birth date')}</dt><dd>{person.birthDate ?? '—'}</dd>
      <dt>{t('Age')}</dt><dd>{person.calendarAge ?? '—'}</dd>
      <dt>{t('Weekly wage')}</dt><dd>{formatCurrencyGbp(person.contract?.weeklyWageGbp)}</dd>
      <dt>{t('Contract expiry')}</dt><dd>{person.contract?.expiresAt ?? '—'}</dd>
      {active.kind === 'player' && <>
        <dt>{t('Birth city')}</dt><dd>{active.record.birthCityName ?? active.record.birthCityUid ?? '—'}</dd>
        <dt>{t('Position')}</dt><dd>{active.record.positionSummary}</dd>
        <dt>{t('Market value')}</dt><dd>{formatCurrencyGbp(active.record.marketValueGbp)}</dd>
        <dt>{t('Height / Weight')}</dt><dd>{active.record.heightCm ?? '—'} cm / {active.record.weightKg ?? '—'} kg</dd>
        <dt>{t('Preferred feet')}</dt><dd>{t('Left / Right')}: {active.record.leftFoot} / {active.record.rightFoot}</dd>
        <dt>{t('Squad number')}</dt><dd>{person.contract?.squadNumber ?? '—'}</dd>
        <dt>{t('International caps')}</dt><dd>{active.record.intCaps}</dd>
        <dt>{t('International goals')}</dt><dd>{active.record.intGoals}</dd>
      </>}
    </dl>
    {active.mode === 'editor' && active.record.private && <details>
      <summary>{t('Ability & Reputation')}</summary>
      <dl className="native-save-selection__facts">
        <dt>{t('Actual CA')}</dt><dd>{active.kind === 'player' ? active.record.private?.actualCa : active.record.private?.staffCa}</dd>
        <dt>{t('Actual PA')}</dt><dd>{active.kind === 'player' ? active.record.private?.potentialAbility : active.record.private?.staffPa}</dd>
        <dt>{t('Home / Current / World Rep')}</dt><dd>{active.record.private.homeReputation} / {active.record.private.currentReputation} / {active.record.private.worldReputation}</dd>
      </dl>
      {active.kind === 'player' && active.record.private && <>
        <AttributePropertyGroup title={t('Hidden Playing Traits (1–20)')} fields={HIDDEN_KEYS.map(({ key, label }) => ({
          key, label: t(label), value: active.record.private?.hiddenPlaying[key]
        }))}/>
        <AttributePropertyGroup title={t('Personality (1–20)')} fields={PERSONALITY_KEYS.map(({ key, label }) => ({
          key, label: t(label), value: active.record.private?.personality?.[key]
        }))}/>
      </>}
    </details>}
    {active.kind === 'player' && <>
      {Object.entries(ATTRIBUTE_GROUPS).map(([group, keys]) => <details key={group}>
        <summary>{t(group)}</summary>
        <AttributePropertyGroup title={t(group)} fields={keys.map(key => ({
          key, label: t(ATTRIBUTE_LABELS[key]), value: active.record.attributes[key]
        }))}/>
      </details>)}
      <details><summary>{t('Positions & Feet')}</summary>
        <AttributePropertyGroup title={t('Positional familiarity (1–20)')} fields={POSITION_KEYS.map(key => ({
          key, label: key, value: active.record.positions[key]
        }))}/>
      </details>
    </>}
    {active.kind === 'staff' && (active.record.attributes ? <details>
      <summary>{t('Coaching, Scouting, Mental & Medical Attributes (1–20)')}</summary>
      <AttributePropertyGroup title={t('Attributes')} fields={STAFF_ATTR_KEYS.map(({ key, label }) => ({
        key, label: t(label), value: active.record.attributes?.[key]
      }))}/>
    </details> : <p>{t('No staff attributes in source')}</p>)}
  </>;
}
