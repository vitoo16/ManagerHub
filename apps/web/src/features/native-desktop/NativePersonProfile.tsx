import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { AttributePropertyGroup, Button } from '@managerhub/ui';
import { ATTRIBUTE_GROUPS, ATTRIBUTE_LABELS } from '@managerhub/domain/player-import';
import { POSITION_KEYS } from '../player-attribute-fields';
import { STAFF_ATTR_KEYS } from '../save-session/staff-attribute-fields';
import { formatCurrencyGbp } from '../format-save-values';
import { nativeSelection, nativeSelectionError } from './native-transport';
import type { NativePersonDetail, NativePersonKind } from './native-person-contract';

export default function NativePersonProfile({ id, kind, uid, onClose }: {
  readonly id: string; readonly kind: NativePersonKind; readonly uid: number; readonly onClose: () => void;
}) {
  const { t } = useTranslation();
  const [detail, setDetail] = useState<NativePersonDetail | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    let current = true;
    void nativeSelection.person(id, kind, uid).then(result => {
      if (current) setDetail(result);
    }).catch(err => {
      if (current) setError(nativeSelectionError(err));
    });
    return () => { current = false; };
  }, [id, kind, uid]);
  const active = detail?.id === id && detail.kind === kind && detail.record.identity.uid === uid ? detail : null;
  const person = active?.record;
  return <section className="native-save-selection__profile" aria-label={t('Native public profile')}>
    <div className="native-save-selection__head">
      <strong>{person?.identity.name ?? t('Native public profile')}</strong>
      <Button variant="quiet" onClick={onClose}>{t('Close native profile')}</Button>
    </div>
    <p>{t('Public details only; CA/PA and private fields remain unavailable.')}</p>
    {error && <p role="alert">{t(error)}</p>}
    {!error && !person && <p role="status">{t('Loading native profile…')}</p>}
    {person && <dl className="native-save-selection__facts">
      <dt>{t('Birth date')}</dt><dd>{person.birthDate ?? '—'}</dd>
      <dt>{t('Age')}</dt><dd>{person.calendarAge ?? '—'}</dd>
      <dt>{t('Weekly wage')}</dt><dd>{formatCurrencyGbp(person.contract?.weeklyWageGbp)}</dd>
      <dt>{t('Contract expiry')}</dt><dd>{person.contract?.expiresAt ?? '—'}</dd>
      {active.kind === 'player' && <>
        <dt>{t('Position')}</dt><dd>{active.record.positionSummary}</dd>
        <dt>{t('Market value')}</dt><dd>{formatCurrencyGbp(active.record.marketValueGbp)}</dd>
        <dt>{t('Height / Weight')}</dt><dd>{active.record.heightCm ?? '—'} cm / {active.record.weightKg ?? '—'} kg</dd>
        <dt>{t('Preferred feet')}</dt><dd>{t('Left / Right')}: {active.record.leftFoot} / {active.record.rightFoot}</dd>
        <dt>{t('Squad number')}</dt><dd>{person.contract?.squadNumber ?? '—'}</dd>
        <dt>{t('International caps')}</dt><dd>{active.record.intCaps}</dd>
        <dt>{t('International goals')}</dt><dd>{active.record.intGoals}</dd>
      </>}
    </dl>}
    {active?.kind === 'player' && <>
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
    {active?.kind === 'staff' && (active.record.attributes ? <details>
      <summary>{t('Coaching, Scouting, Mental & Medical Attributes (1–20)')}</summary>
      <AttributePropertyGroup title={t('Attributes')} fields={STAFF_ATTR_KEYS.map(({ key, label }) => ({
        key, label: t(label), value: active.record.attributes?.[key]
      }))}/>
    </details> : <p>{t('No staff attributes in source')}</p>)}
  </section>;
}
