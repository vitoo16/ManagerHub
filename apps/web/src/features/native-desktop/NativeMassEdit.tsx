import { useId, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button, SectionTabs } from '@managerhub/ui';
import { signedId } from './native-contract';
import { fieldSpec, massFields, presetChoices, type BatchPreview, type BatchRequest, type MassEntity, type PresetId } from './native-draft-contract';
import { BatchSummary, NativeDraftPreview } from './NativeDraftPreview';
import { nativeSelection, nativeSelectionError } from './native-transport';
import { draftFieldLabel } from '../save-session/draft-field-label';

const SECTIONS = [
  { id: 'quick', label: 'Mass Edit Players' }, { id: 'player', label: 'Player fields' },
  { id: 'staff', label: 'Staff fields' }, { id: 'club', label: 'Club fields' }
] as const;
type Section = typeof SECTIONS[number]['id'];

function parseNumber(raw: string, minimum: number, maximum: number): number | null {
  const trimmed = raw.trim();
  const value = Number(trimmed);
  return /^-?\d+$/u.test(trimmed) && Number.isSafeInteger(value) && value >= minimum && value <= maximum ? value : null;
}

interface Props {
  readonly id: string; readonly managedClubUid: number | null; readonly onApply: (token: string) => void;
}

export default function NativeMassEdit(props: Props) {
  const { t } = useTranslation();
  const id = useId();
  const [section, setSection] = useState<Section>('quick');
  return <div className="native-save-selection__detail">
    <p>{t('Drafts are session-only. Previewing and applying does not write the source file.')}</p>
    <SectionTabs<Section> id={id} label={t('Mass edit sections')} items={SECTIONS.map(item => ({ ...item, label: t(item.label) }))} active={section} onChange={setSection}/>
    <div role="tabpanel" id={id + '-panel'} aria-labelledby={id + '-tab-' + section}>
      <MassForm key={section} {...props} section={section}/>
    </div>
  </div>;
}

function MassForm({ id, managedClubUid, onApply, section }: Props & { readonly section: Section }) {
  const { t } = useTranslation();
  const fieldId = useId();
  const presetId = useId();
  const quick = section === 'quick';
  const kind: MassEntity = quick ? 'player' : section;
  const available = massFields(kind);
  const [field, setField] = useState(available[0] ?? '');
  const [search, setSearch] = useState('');
  const [all, setAll] = useState(false);
  const [club, setClub] = useState(quick && managedClubUid !== null ? String(managedClubUid) : '');
  const [maximumAge, setMaximumAge] = useState('');
  const [ca, setCa] = useState('');
  const [morale, setMorale] = useState('');
  const [raw, setRaw] = useState('');
  const [preset, setPreset] = useState<PresetId>('inspire_team');
  const [result, setResult] = useState<BatchPreview | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const invalidate = () => { setResult(null); setError(null); };
  const clubUid = club.trim() && /^-?\d+$/u.test(club.trim()) ? Number(club) : null;
  const validClub = !club.trim() || signedId(clubUid);
  const age = maximumAge.trim() ? parseNumber(maximumAge, 14, 99) : null;
  const range = fieldSpec(kind, field)?.range;
  const number = range ? parseNumber(raw, range[0]!, range[1]!) : null;
  const caValue = parseNumber(ca, 1, 200);
  const moraleValue = parseNumber(morale, 1, 20);
  const fields = quick ? [
    ...(caValue === null ? [] : [{ field: 'actualCa', value: caValue }]),
    ...(moraleValue === null ? [] : [{ field: 'morale', value: moraleValue }])
  ] : number === null ? [] : [{ field, value: number }];
  const validNumbers = quick ? (!ca.trim() || caValue !== null) && (!morale.trim() || moraleValue !== null) &&
    (!maximumAge.trim() || age !== null) : number !== null;
  const scoped = all || !!search.trim() || clubUid !== null;
  const valid = scoped && validClub && validNumbers && fields.length > 0;

  async function review(request: BatchRequest) {
    setBusy(true); invalidate();
    try { setResult(await nativeSelection.previewBatchDraft(id, request)); }
    catch (err) { setError(nativeSelectionError(err)); }
    finally { setBusy(false); }
  }

  return <div className="native-save-selection__detail">
    {quick && managedClubUid !== null && <div className="native-save-selection__head">
      <label htmlFor={presetId}>{t('Managed club presets')}</label><select id={presetId} value={preset} disabled={busy} onChange={event => { setPreset(event.target.value as PresetId); invalidate(); }}>
        {presetChoices('club').map(item => <option key={item.id} value={item.id}>{t(item.label)}</option>)}
      </select>
      <Button variant="quiet" disabled={busy} onClick={() => void review({ type: 'preset', kind: 'club', uid: managedClubUid, preset })}>{t('Preview managed club preset')}</Button>
    </div>}
    <form className="native-save-selection__detail" onSubmit={event => {
      event.preventDefault();
      if (valid && !busy) void review({ type: 'mass', kind, scope: { all, search: search.trim(), clubUid, maximumAge: quick ? age : null }, fields });
    }}>
      <div className="native-save-selection__head">
        <label><input type="checkbox" checked={all} disabled={busy} onChange={event => {
          setAll(event.target.checked); setSearch(''); setClub(''); invalidate();
        }}/>{t('Include all records of this type')}</label>
        {!quick && <label>{t('Search name, UID, club or nation')} <input type="search" maxLength={128} value={search} disabled={busy || all}
          onChange={event => { setSearch(event.target.value); invalidate(); }}/></label>}
        {kind !== 'club' && <label>{t('Filter by club UID')} <input inputMode="numeric" maxLength={11} aria-invalid={!validClub} value={club} disabled={busy || all}
          onChange={event => { setClub(event.target.value); invalidate(); }}/></label>}
      </div>
      {!scoped && <p>{t('Enter a filter or explicitly include all records.')}</p>}
      <div className="native-save-selection__head">
        {quick ? <>
          <label>{t('Maximum age')} <input type="number" min={14} max={99} step={1} value={maximumAge} disabled={busy} onChange={event => { setMaximumAge(event.target.value); invalidate(); }}/></label>
          <label>{t('Actual CA')} <input type="number" min={1} max={200} step={1} value={ca} disabled={busy} onChange={event => { setCa(event.target.value); invalidate(); }}/></label>
          <label>{t('Morale')} <input type="number" min={1} max={20} step={1} value={morale} disabled={busy} onChange={event => { setMorale(event.target.value); invalidate(); }}/></label>
        </> : <>
          <label htmlFor={fieldId}>{t('Draft field')}</label><select id={fieldId} value={field} disabled={busy} onChange={event => { setField(event.target.value); setRaw(''); invalidate(); }}>
            {available.map(id => <option key={id} value={id}>{t(draftFieldLabel({ entityKind: kind, field: id }))}</option>)}
          </select>
          <label>{t('Proposed value')} <input type="number" min={range?.[0]} max={range?.[1]} step={1} required value={raw} disabled={busy} onChange={event => { setRaw(event.target.value); invalidate(); }}/></label>
        </>}
      </div>
      <p>{t('Native bulk changes are limited to 2,048 fields per transaction. Narrow the scope if the limit is reached.')}</p>
      <Button type="submit" variant="primary" disabled={!valid || busy}>{t('Preview mass edit')}</Button>
    </form>
    {busy && <p role="status">{t('Preparing native draft preview…')}</p>}
    {error && <p role="alert">{t(error)}</p>}
    {result && <>
      <BatchSummary counts={result.counts}/>
      {result.preview ? <NativeDraftPreview key={result.preview.token} busy={busy} preview={result.preview} onApply={onApply}/> : <p>{t('No draft changes to apply.')}</p>}
    </>}
  </div>;
}
