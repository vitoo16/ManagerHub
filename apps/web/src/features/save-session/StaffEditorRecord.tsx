import { useMemo } from 'react';
import { useTranslation } from 'react-i18next';
import { evaluateFm2013StaffCoaching } from '@managerhub/domain';
import type { DecodedSaveStaff, StaffDraftPatch } from '@managerhub/domain/fm2013-offline';
import { AttributePropertyGroup } from '@managerhub/ui';
import { clampInt } from './editor-number';
import { STAFF_ATTR_KEYS } from './staff-attribute-fields';
import { STAFF_SCALAR_FIELDS } from './staff-scalar-fields';
import { EditorRecordSections, type EditorSection } from './EditorRecordSections';
import { EditorScalarFields } from './EditorScalarFields';
import { EditorReadOnlyDetails } from './EditorReadOnlyDetails';

const STAFF_SECTIONS = [
  { id: 'general', label: 'Ability & Reputation' },
  { id: 'profile', label: 'Profile' },
  { id: 'contract', label: 'Active Contract' },
  { id: 'coaching', label: 'Coaching attributes' },
  { id: 'specialist', label: 'Mental & specialist attributes' },
  { id: 'ratings', label: 'Coaching star estimates' }
] as const satisfies readonly { id: EditorSection; label: string }[];

interface Props {
  readonly staffMember: DecodedSaveStaff;
  readonly applyStaffField: (label: string, patch: StaffDraftPatch) => void;
}

export function StaffEditorRecord({ staffMember, applyStaffField }: Props) {
  const { t } = useTranslation();
  const coaching = useMemo(() => evaluateFm2013StaffCoaching(staffMember.attributes), [staffMember.attributes]);
  return <EditorRecordSections label="Staff editor sections" items={STAFF_SECTIONS}>
    {section => <div className="editor-section">
      {section === 'general' && <>
        <h3>{t('Ability & Reputation')}</h3>
        <EditorScalarFields record={staffMember} fields={STAFF_SCALAR_FIELDS.filter(field => field.section === section)} onEdit={applyStaffField}/>
        {staffMember.staffPa < 1 && <p className="editor-notice">{t('Stored PA code')}: {staffMember.staffPa}</p>}
      </>}
      {section === 'profile' && <>
        <h3>{t('Profile')}</h3>
        <EditorReadOnlyDetails fields={[
          ['UID', staffMember.uid], ['Name', staffMember.displayName], ['Birth date', staffMember.birthDate],
          ['Age', staffMember.calendarAge], ['Nation', staffMember.primaryNationName], ['Club', staffMember.clubName],
          ['Human manager', t(staffMember.isHuman ? 'Yes' : 'No')], ['Job code', staffMember.jobType]
        ]}/>
      </>}
      {section === 'contract' && <>
        <h3>{t('Active Contract')}</h3>
        <EditorReadOnlyDetails fields={[[ 'Club', staffMember.clubName ]]}/>
        <EditorScalarFields record={staffMember} fields={STAFF_SCALAR_FIELDS.filter(field => field.section === section)} onEdit={applyStaffField}/>
        <label className="editor-field">
          <span>{t('Contract expiry')}</span>
          <input type="date" disabled={staffMember.contractExpiresAt == null} value={staffMember.contractExpiresAt ?? ''}
            onChange={event => {
              const value = event.currentTarget.value;
              if (staffMember.contractExpiresAt != null && /^\d{4}-\d{2}-\d{2}$/u.test(value)) {
                applyStaffField('Edit Staff Contract Expiry', { contractExpiresAt: value });
              }
            }}/>
        </label>
      </>}
      {(section === 'coaching' || section === 'specialist') && (staffMember.attributes ? <AttributePropertyGroup
        title={t(section === 'coaching' ? 'Coaching attributes' : 'Mental & specialist attributes')}
        fields={STAFF_ATTR_KEYS.filter(item => item.group === section).map(item => ({
          key: item.key, label: t(item.label), value: staffMember.attributes?.[item.key]
        }))}
        onChange={(key, raw, previous) => applyStaffField(`Edit ${key}`, { attributes: { [key]: clampInt(raw, previous, 1, 20) } })}/>
        : <p className="editor-notice">{t('No staff attribute data.')}</p>)}
      {section === 'ratings' && <>
        <h3>{t('Coaching star estimates')}{coaching && ` (DDM: ${coaching.ddm}/60)`}</h3>
        <p className="module-disclaimer">{t('Community formula for FM2013. Numeric parity has not been independently verified.')}</p>
        {coaching ? <div className="editor-field-grid editor-field-grid--compact">
          {coaching.categories.map(cat => <div key={cat.id} className="insight-line">
            <span>{t(cat.label)}</span><strong>{cat.stars.toFixed(1)}★</strong>
          </div>)}
        </div> : <p className="editor-notice">{t('No staff attribute data.')}</p>}
      </>}
    </div>}
  </EditorRecordSections>;
}
