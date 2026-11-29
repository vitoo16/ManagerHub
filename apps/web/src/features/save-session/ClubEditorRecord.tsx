import { useTranslation } from 'react-i18next';
import type { DecodedSaveDatabase, DecodedSaveClub, ClubDraftPatch, ClubSquadPresetKind } from '@managerhub/domain/fm2013-offline';
import { Button } from '@managerhub/ui';
import { EditorRecordSections, type EditorSection } from './EditorRecordSections';
import { EditorScalarFields } from './EditorScalarFields';
import { EditorReadOnlyDetails } from './EditorReadOnlyDetails';
import { CLUB_SCALAR_FIELDS } from './club-scalar-fields';
import { ClubRelatedRecords } from './ClubRelatedRecords';
import type { EditorRecordState, EditorRecordTarget } from './editor-records';

const CLUB_SECTIONS = [
  { id: 'general', label: 'Finances' },
  { id: 'profile', label: 'Profile' },
  { id: 'facilities', label: 'Facilities' },
  { id: 'related', label: 'Related records' },
  { id: 'presets', label: 'Club presets' }
] as const satisfies readonly { id: EditorSection; label: string }[];

interface Props {
  readonly club: DecodedSaveClub;
  readonly database: DecodedSaveDatabase;
  readonly recordState: EditorRecordState | null;
  readonly onOpenRecord: (record: EditorRecordTarget) => void;
  readonly applyClubField: (label: string, patch: ClubDraftPatch) => void;
  readonly applyClubPreset: (targetClubUid: number, preset: ClubSquadPresetKind, label: string) => void;
}

export function ClubEditorRecord({ club, database, recordState, onOpenRecord, applyClubField, applyClubPreset }: Props) {
  const { t } = useTranslation();
  return <EditorRecordSections label="Club editor sections" items={CLUB_SECTIONS}>
    {section => <div className="editor-section">
      {section === 'general' && <>
        <h3>{t('Finances')}</h3>
        <EditorReadOnlyDetails fields={[[ 'Weekly wage bill (£)', club.weeklyWageBillGbp ]]}/>
        <EditorScalarFields record={club} fields={CLUB_SCALAR_FIELDS.filter(field => field.section === section)} onEdit={applyClubField}/>
        {club.financeType === 'none' && <p className="editor-notice">{t('No club finance data.')}</p>}
      </>}
      {section === 'profile' && <>
        <h3>{t('Profile')}</h3>
        <EditorReadOnlyDetails fields={[
          ['UID', club.uid], ['Name', club.fullName], ['Nation', club.nationName], ['City', club.cityName],
          ['Reputation', club.firstTeamReputation], ['Professional status code', club.professionalStatus],
          ['Player count', club.playerCount], ['Staff count', club.staffCount],
          ['Stadium', club.primaryStadiumUid == null ? null : database.stadiums.find(s => s.uid === club.primaryStadiumUid)?.customName ?? `#${club.primaryStadiumUid}`]
        ]}/>
        <EditorScalarFields record={club} fields={CLUB_SCALAR_FIELDS.filter(field => field.section === section)} onEdit={applyClubField}/>
      </>}
      {section === 'facilities' && <>
        <h3>{t('Facilities')}</h3>
        <EditorScalarFields record={club} fields={CLUB_SCALAR_FIELDS.filter(field => field.section === section)} onEdit={applyClubField}/>
      </>}
      {section === 'related' && <ClubRelatedRecords database={database} clubUid={club.uid} recordState={recordState} onOpen={onOpenRecord}/>}
      {section === 'presets' && <div className="editor-presets">
        <strong>{t('Club presets')}:</strong>
        <Button type="button" onClick={() => applyClubPreset(club.uid, 'inspire_team', 'Inspire Squad')}>{t('Inspire squad')}</Button>
        <Button type="button" onClick={() => applyClubPreset(club.uid, 'heal_fitness_morale_team', 'Heal & Boost Fitness')}>{t('Heal & max fitness squad')}</Button>
        <Button type="button" onClick={() => applyClubPreset(club.uid, 'match_squad_ca_pa', 'Match Squad CA to PA')}>{t('Match squad CA to PA')}</Button>
        <Button type="button" onClick={() => applyClubPreset(club.uid, 'boost_finances_facilities', 'Boost Finances & Facilities')}>{t('Max facilities & £250M balance')}</Button>
      </div>}
    </div>}
  </EditorRecordSections>;
}
