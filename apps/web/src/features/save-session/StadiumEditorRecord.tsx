import { useTranslation } from 'react-i18next';
import type { DecodedSaveStadium, StadiumDraftPatch } from '@managerhub/domain/fm2013-offline';
import { EditorRecordSections, type EditorSection } from './EditorRecordSections';
import { EditorScalarFields } from './EditorScalarFields';
import { STADIUM_FIELDS } from './stadium-scalar-fields';
import { EditorReadOnlyDetails } from './EditorReadOnlyDetails';

const STADIUM_SECTIONS = [
  { id: 'general', label: 'Stadium Capacities' },
  { id: 'profile', label: 'Profile' }
] as const satisfies readonly { id: EditorSection; label: string }[];

interface Props {
  readonly stadium: DecodedSaveStadium;
  readonly applyStadiumField: (label: string, patch: StadiumDraftPatch) => void;
}

export function StadiumEditorRecord({ stadium, applyStadiumField }: Props) {
  const { t } = useTranslation();
  const nameSource = stadium.nameProvenance === 'decoded_save' ? 'Inline in save' :
    stadium.nameProvenance === 'lang_db' ? 'Resolved via lang_db.dat' : 'Base name in lang_db.dat';
  const fields = STADIUM_FIELDS.map(field => field.id === 'capacity'
    ? { ...field, min: Math.max(field.min, Math.min(field.max, stadium.seatingCapacity)) }
    : field.id === 'seatingCapacity' ? { ...field, max: Math.min(field.max, Math.max(field.min, stadium.capacity)) } : field);
  return <EditorRecordSections label="Stadium editor sections" items={STADIUM_SECTIONS}>
    {section => <div className="editor-section">
      {section === 'general' && <>
        <h3>{t('Stadium Capacities')}</h3>
        <p className="module-disclaimer">{t('Seating cannot exceed total capacity. Reduce seating before reducing capacity.')}</p>
        <EditorScalarFields record={stadium} fields={fields} onEdit={applyStadiumField}/>
      </>}
      {section === 'profile' && <>
        <h3>{t('Profile')}</h3>
        <EditorReadOnlyDetails fields={[
          ['UID', stadium.uid], ['Name', stadium.customName], ['Name source', t(nameSource)],
          ['Owner', stadium.ownerClubName ?? (stadium.ownerClubUid == null ? null : `#${stadium.ownerClubUid}`)],
          ['City', stadium.cityName ?? (stadium.cityUid == null ? null : `#${stadium.cityUid}`)],
          ['Latitude', stadium.latitude], ['Longitude', stadium.longitude]
        ]}/>
      </>}
    </div>}
  </EditorRecordSections>;
}
