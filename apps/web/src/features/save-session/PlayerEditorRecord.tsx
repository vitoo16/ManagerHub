import { lazy, Suspense } from 'react';
import { useTranslation } from 'react-i18next';
import { projectSavePlayer, type DecodedSaveDatabase, type PlayerDraftPatch, type PlayerPresetKind } from '@managerhub/domain/fm2013-offline';
import { EditorNumberField } from './EditorNumberField';
import { PLAYER_SCALAR_FIELDS } from './player-scalar-fields';
import { AttributePropertyGroup, Button } from '@managerhub/ui';
import { clampInt } from './editor-number';
import { EditorRecordSections, type EditorSection } from './EditorRecordSections';
import PlayerAttributeTable from '../PlayerAttributeTable';
import { HIDDEN_KEYS, PERSONALITY_KEYS, POSITION_KEYS } from '../player-attribute-fields';

import { AbilityBudgetFields } from '../AbilityBudgetFields';
const PlayerDevelopmentPanel = lazy(() => import('../PlayerDevelopmentPanel'));

const PLAYER_SECTIONS = [
  { id: 'general', label: 'Ability & Reputation' },
  { id: 'profile', label: 'Profile' },
  { id: 'contract', label: 'Active Contract' },
  { id: 'attributes', label: 'Attributes' },
  { id: 'hidden', label: 'Hidden Playing Traits (1–20)' },
  { id: 'personality', label: 'Personality (1–20)' },
  { id: 'positions', label: 'Positions & Feet' },
  { id: 'presets', label: 'Quick presets' },
  { id: 'development', label: 'Development' }
] as const satisfies readonly { id: EditorSection; label: string }[];

interface Props {
  readonly player: DecodedSaveDatabase['players'][number];
  readonly source: DecodedSaveDatabase['source'];
  readonly draft?: PlayerDraftPatch;
  readonly applyPlayerField: (label: string, patch: PlayerDraftPatch) => void;
  readonly applyPlayerPreset: (preset: PlayerPresetKind, label: string) => void;
}

export function PlayerEditorRecord({ player, source, draft, applyPlayerField, applyPlayerPreset }: Props) {
  const { t } = useTranslation();
  const scalarFields = (section: EditorSection) => PLAYER_SCALAR_FIELDS.filter(field => field.section === section).map(field => (
    <EditorNumberField key={field.id} label={t(field.id === 'actualCa' && draft?.actualCa !== undefined ? 'Draft CA' :
      field.id === 'potentialAbility' && draft?.potentialAbility !== undefined ? 'Draft PA' : field.label) + field.suffix} min={field.min} max={field.max}
      step={field.step} commitOnBlur value={field.read(player)} onChange={value => applyPlayerField(`Edit ${field.label}`, field.patch(value))}/>
  ));
  return <EditorRecordSections label="Player editor sections" items={PLAYER_SECTIONS}>
    {section => <>
      {section === 'general' && <div className="editor-section">
        <h3>{t('Ability & Reputation')}</h3>
        <div className="editor-field-grid">{scalarFields('general')}</div>
        {player.potentialAbility < 1 && <p className="editor-notice">{t('Stored PA code')}: {player.potentialAbility}</p>}
        <AbilityBudgetFields visibility="editor" editor edition={source.edition} build={source.build} ca={player.actualCa} pa={player.potentialAbility}
          playerContext={player}/>
      </div>}
      {section === 'profile' && <div className="editor-section">
        <h3>{t('Profile')}</h3>
        <dl className="editor-profile-grid">
          <div><dt>{t('UID')}</dt><dd>{player.uid}</dd></div>
          <div><dt>{t('Name')}</dt><dd>{player.fullName || player.displayName}</dd></div>
          <div><dt>{t('Birth date')}</dt><dd>{player.birthDate ?? '—'}</dd></div>
          <div><dt>{t('Age')}</dt><dd>{player.calendarAge ?? '—'}</dd></div>
          <div><dt>{t('Nation')}</dt><dd>{player.primaryNationName ?? '—'}</dd></div>
          <div><dt>{t('Club')}</dt><dd>{player.clubName ?? '—'}</dd></div>
          {player.isLoanedIn && <div><dt>{t('On loan from')}</dt><dd>{player.parentClubName ?? '—'}</dd></div>}
          <div><dt>{t('Physical condition')}</dt><dd>{t('Not decoded')}</dd></div>
        </dl>
        <div className="editor-field-grid">{scalarFields('profile')}</div>
      </div>}
      {section === 'development' && <Suspense fallback={<p role="status">{t('Loading…')}</p>}>
        <PlayerDevelopmentPanel visibility="editor" player={projectSavePlayer(player, source, 'editor', draft)} edition={source.edition}
          build={source.build} sourceId={source.saveId}/>
      </Suspense>}
      {section === 'contract' && (player.contract ? <div className="editor-section">
        <h3>{t('Active Contract')}</h3>
        <dl className="editor-profile-grid">
          <div><dt>{t('Club')}</dt><dd>{player.contract.clubName ?? '—'}</dd></div>
          <div><dt>{t('Joined date')}</dt><dd>{player.contract.joinedAt ?? '—'}</dd></div>
        </dl>
        <div className="editor-field-grid">
          {scalarFields('contract')}
          <label className="editor-field">
            <span>{t('Contract expiry')}</span>
            <input type="date" value={player.contract.expiresAt ?? ''}
              disabled={player.contract.expiresAt == null}
              onChange={event => {
                const value = event.currentTarget.value;
                if (player.contract?.expiresAt != null && /^\d{4}-\d{2}-\d{2}$/u.test(value)) {
                  applyPlayerField('Edit Contract Expiry', { contractExpiresAt: value });
                }
              }}/>
          </label>
        </div>
      </div> : <p className="editor-notice">{t('No active contract data.')}</p>)}
      {section === 'personality' && (player.personality ? <AttributePropertyGroup
        title={t('Personality (1–20)')}
        fields={PERSONALITY_KEYS.map(item => ({
          key: item.key, label: t(item.label), value: player.personality?.[item.key]
        }))}
        onChange={(key, raw, previous) => applyPlayerField(`Edit ${key}`, {
          personality: { [key]: clampInt(raw, previous, 1, 20) }
        })}/> : <p className="editor-notice">{t('No personality data.')}</p>)}
      {section === 'attributes' && <PlayerAttributeTable attributes={player.attributes}
        onChange={(key, raw, previous) => applyPlayerField(`Edit ${key}`, {
          attributes: { [key]: clampInt(raw, previous, 1, 20) }
        })}/>}
      {section === 'hidden' && <AttributePropertyGroup
        title={t('Hidden Playing Traits (1–20)')}
        fields={HIDDEN_KEYS.map(item => ({
          key: item.key, label: t(item.label), value: player.hiddenPlaying[item.key]
        }))}
        onChange={(key, raw, previous) => applyPlayerField(`Edit ${key}`, {
          hiddenPlaying: { [key]: clampInt(raw, previous, 1, 20) }
        })}/>}
      {section === 'positions' && <>
        <div className="editor-section">
          <h3>{t('Preferred feet')} (1–20)</h3>
          <div className="editor-field-grid">
            {scalarFields('positions')}
          </div>
        </div>
        <div className="editor-section">
          <h3>{t('Positional familiarity (1–20)')}</h3>
          <div className="editor-field-grid editor-field-grid--compact">
            {POSITION_KEYS.map(pos => <EditorNumberField key={pos} label={pos} min={1} max={20}
              value={player.positions[pos]} onChange={value => applyPlayerField(`Edit ${pos}`, {
                positions: { [pos]: value }
              })}/>)}
          </div>
        </div>
      </>}
      {section === 'presets' && <div className="editor-presets">
        <strong>{t('Quick presets')}:</strong>
        <Button type="button" onClick={() => applyPlayerPreset('inspire_morale', 'Inspire Player')}>{t('Inspire morale')}</Button>
        <Button type="button" disabled={player.potentialAbility < 1} onClick={() => applyPlayerPreset('match_ca_to_pa', 'Match CA to PA')}>{t('Match CA to PA')}</Button>
        <Button type="button" disabled={player.potentialAbility < 1} onClick={() => applyPlayerPreset('wonderkid_pa_200', 'Wonderkid PA 200')}>{t('Wonderkid (PA 200)')}</Button>
        <Button type="button" onClick={() => applyPlayerPreset('perfect_model_professional', 'Model Professional')}>{t('Model Professional')}</Button>
        <Button type="button" onClick={() => applyPlayerPreset('natural_all_positions', 'All Positions 20')}>{t('All positions 20')}</Button>
        {player.contract?.expiresAt && <Button type="button" onClick={() => applyPlayerPreset('extend_contract_5y', 'Extend Contract +5y')}>{t('Extend contract +5y')}</Button>}
      </div>}
    </>}
  </EditorRecordSections>;
}
