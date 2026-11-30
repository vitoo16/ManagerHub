import { lazy, Suspense, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { AttributePropertyGroup } from '@managerhub/ui';
import { ATTRIBUTE_GROUPS, ATTRIBUTE_LABELS } from '@managerhub/domain/player-import';
import { HIDDEN_KEYS, PERSONALITY_KEYS, POSITION_KEYS } from '../player-attribute-fields';
import { STAFF_ATTR_KEYS } from '../save-session/staff-attribute-fields';
import { formatCurrencyGbp } from '../format-save-values';
import type { NativePersonDetail } from './native-person-contract';

const NativeRoleAnalysis = lazy(() => import('./NativeRoleAnalysis'));

export default function NativePersonProfile({ detail: active }: { readonly detail: NativePersonDetail }) {
  const { t } = useTranslation();
  const person = active.record;
  const [showRoles, setShowRoles] = useState(false);
  return <>
    <p>{t(active.mode === 'editor' ? 'Source values; use the native draft editor to stage changes. Native writing is disabled.' : 'Public details only; CA/PA and private fields remain unavailable.')}</p>
    <dl className="native-save-selection__facts">
      <dt>{t('Primary nation')}</dt><dd>{person.primaryNationName ?? person.primaryNationUid ?? '—'}</dd>
      <dt>{t('Club')}</dt><dd>{person.clubName ?? person.identity.clubUid ?? '—'}</dd>
      <dt>{t('Birth date')}</dt><dd>{person.birthDate ?? '—'}</dd>
      <dt>{t('Age')}</dt><dd>{person.calendarAge ?? '—'}</dd>
      <dt>{t('Weekly wage')}</dt><dd>{formatCurrencyGbp(person.contract?.weeklyWageGbp)}</dd>
      <dt>{t('Contract expiry')}</dt><dd>{person.contract?.expiresAt ?? '—'}</dd>
      <dt>{t('Joined date')}</dt><dd>{person.contract?.joinedAt ?? '—'}</dd>
      {active.kind === 'staff' && <>
        <dt>{t('Human manager')}</dt><dd>{t(active.record.isHuman ? 'Yes' : 'No')}</dd>
        <dt>{t('Job code')}</dt><dd>{person.contract?.jobType ?? '—'}</dd>
      </>}
      {active.kind === 'player' && <>
        <dt>{t('Birth city')}</dt><dd>{active.record.birthCityName ?? active.record.birthCityUid ?? '—'}</dd>
        {active.record.isLoanedIn && <><dt>{t('On loan from')}</dt><dd>{active.record.parentClubName ?? active.record.parentClubUid ?? '—'}</dd></>}
        <dt>{t('Position')}</dt><dd>{active.record.positionSummary}</dd>
        <dt>{t('Market value')}</dt><dd>{formatCurrencyGbp(active.record.marketValueGbp)}</dd>
        <dt>{t('Morale')}</dt><dd>{active.record.morale ?? '—'}</dd>
        <dt>{t('Height / Weight')}</dt><dd>{active.record.heightCm ?? '—'} cm / {active.record.weightKg ?? '—'} kg</dd>
        <dt>{t('Preferred feet')}</dt><dd>{t('Left / Right')}: {active.record.leftFoot} / {active.record.rightFoot}</dd>
        <dt>{t('Squad number')}</dt><dd>{person.contract?.squadNumber ?? '—'}</dd>
        <dt>{t('International caps')}</dt><dd>{active.record.intCaps}</dd>
        <dt>{t('International goals')}</dt><dd>{active.record.intGoals}</dd>
      </>}
    </dl>
    <details><summary>{t('Source names')}</summary>
      <dl className="native-save-selection__facts">
        <dt>{t('First name')}</dt><dd>{person.firstName || '—'}</dd>
        <dt>{t('Last name')}</dt><dd>{person.lastName || '—'}</dd>
        <dt>{t('Common name')}</dt><dd>{person.commonName ?? '—'}</dd>
        {active.kind === 'player' && <><dt>{t('Full name')}</dt><dd>{active.record.fullName || '—'}</dd></>}
      </dl>
    </details>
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
      <details onToggle={event => setShowRoles(event.currentTarget.open)}>
        <summary>{t('Role fit')}</summary>
        {active.mode === 'editor' && <p>{t('Role scores use staged attributes; positional familiarity is from the source.')}</p>}
        {showRoles && <Suspense fallback={<p role="status">{t('Loading native role analysis…')}</p>}><NativeRoleAnalysis id={active.id} player={active.record}/></Suspense>}
      </details>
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
