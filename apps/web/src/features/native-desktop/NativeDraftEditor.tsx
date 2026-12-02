import { useEffect, useId, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '@managerhub/ui';
import { draftFieldLabel } from '../save-session/draft-field-label';
import NativeAbilityBudget from './NativeAbilityBudget';
import { BatchSummary, NativeDraftPreview } from './NativeDraftPreview';
import { fieldSpec, presetChoices, type BatchCounts, type PresetId, type DraftEntity, type DraftFields, type DraftInput, type DraftPreview, type DraftValue } from './native-draft-contract';
import { nativeSelection, nativeSelectionError } from './native-transport';

export default function NativeDraftEditor({ id, kind, uid, onApply }: {
  readonly id: string; readonly kind: DraftEntity; readonly uid: number;
  readonly onApply: (token: string) => void;
}) {
  const { t } = useTranslation();
  const fieldId = useId();
  const inputId = useId();
  const presetId = useId();
  const [data, setData] = useState<DraftFields | null>(null);
  const [field, setField] = useState('');
  const [raw, setRaw] = useState('');
  const [queued, setQueued] = useState<ReadonlyMap<string, DraftValue>>(new Map());
  const [preview, setPreview] = useState<DraftPreview | null>(null);
  const [counts, setCounts] = useState<BatchCounts | null>(null);
  const availablePresets = kind === 'player' || kind === 'club' ? presetChoices(kind) : [];
  const [preset, setPreset] = useState<PresetId | ''>(availablePresets[0]?.id ?? '');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let current = true;
    void nativeSelection.draftFields(id, kind, uid).then(result => {
      if (!current) return;
      setData(result);
      setField(result.fields[0]?.field ?? '');
      setRaw(String(result.fields[0]?.value ?? ''));
    }).catch(err => { if (current) setError(nativeSelectionError(err)); });
    return () => { current = false; };
  }, [id, kind, uid]);

  const active = data?.id === id ? data : null;
  const selected = active?.fields.find(item => item.field === field);
  const range = fieldSpec(kind, field)?.range;
  const label = (field: string) => t(draftFieldLabel({ entityKind: kind, field }));
  const clearPreview = () => { setPreview(null); setCounts(null); };
  const queue = (value: DraftValue) => {
    const next = new Map(queued);
    if (value === selected?.value) next.delete(field);
    else next.set(field, value);
    setQueued(next);
    clearPreview();
    setError(null);
  };
  const review = async () => {
    setBusy(true);
    setError(null);
    clearPreview();
    const inputs: DraftInput[] = Array.from(queued, ([field, value]) => ({ kind, uid, field, value }));
    try { setPreview(await nativeSelection.previewDraft(id, inputs)); }
    catch (err) { setError(nativeSelectionError(err)); }
    finally { setBusy(false); }
  };
  const reviewPreset = async () => {
    if (!preset || (kind !== 'player' && kind !== 'club') || queued.size) return;
    setBusy(true); setError(null); clearPreview();
    try {
      const result = await nativeSelection.previewBatchDraft(id, { type: 'preset', kind, uid, preset });
      setCounts(result.counts); setPreview(result.preview);
    } catch (err) { setError(nativeSelectionError(err)); }
    finally { setBusy(false); }
  };
  return <div className="native-save-selection__detail">
    <p>{t('Drafts are session-only. Previewing and applying does not write the source file.')}</p>
    {availablePresets.length > 0 && <div className="native-save-selection__head">
      <label htmlFor={presetId}>{t('Native record preset')}</label><select id={presetId} disabled={busy || queued.size > 0} value={preset} onChange={event => {
        setPreset(event.target.value as PresetId); clearPreview();
      }}>{availablePresets.map(item => <option key={item.id} value={item.id}>{t(item.label)}</option>)}</select>
      <Button variant="quiet" disabled={busy || queued.size > 0} onClick={() => void reviewPreset()}>{t('Preview preset')}</Button>
    </div>}
    {error && <p role="alert">{t(error)}</p>}
    {!active && !error && <p role="status">{t('Loading native draft fields…')}</p>}
    {active && kind === 'player' && <NativeAbilityBudget key={JSON.stringify([id, uid, preview?.token ?? null])} id={id} uid={uid} previewToken={preview?.token ?? null}/>}
    {active && !active.fields.length && <p>{t('No editable fields in this source record.')}</p>}
    {selected && <form className="native-save-selection__detail" onSubmit={event => {
      event.preventDefault();
      if (raw !== '') queue(range ? Number(raw) : raw);
    }}>
      <label htmlFor={fieldId}>{t('Draft field')}</label>
      <select id={fieldId} value={field} disabled={busy} onChange={event => {
        const next = event.target.value;
        setField(next);
        setRaw(String(queued.get(next) ?? active?.fields.find(item => item.field === next)?.value ?? ''));
      }}>
        {active?.fields.map(item => <option key={item.field} value={item.field}>{label(item.field)}</option>)}
      </select>
      <dl className="native-save-selection__facts">
        <dt>{t('Source value')}</dt><dd>{selected.original}</dd>
        <dt>{t('Draft value')}</dt><dd>{selected.value}</dd>
      </dl>
      <label htmlFor={inputId}>{t('Proposed value')}</label>
      <input id={inputId} type={range ? 'number' : 'date'} min={range?.[0] ?? '1850-01-01'} max={range?.[1] ?? '2200-12-31'}
        step={range ? 1 : undefined} value={raw} required disabled={busy} onChange={event => { setRaw(event.target.value); clearPreview(); }}/>
      <Button type="submit" variant="quiet" disabled={busy}>{t('Queue draft field')}</Button>
    </form>}
    {queued.size > 0 && <>
      <ul>{Array.from(queued, ([field, value]) => <li key={field}>{label(field)}: {value}{' '}
        <Button variant="quiet" disabled={busy} aria-label={t('Remove queued field') + ': ' + label(field)} onClick={() => {
          const next = new Map(queued); next.delete(field); setQueued(next); clearPreview();
          if (field === selected?.field) setRaw(String(selected.value));
        }}>{t('Remove')}</Button></li>)}</ul>
      <Button variant="quiet" disabled={busy} onClick={() => void review()}>{t('Preview changes')}</Button>
    </>}
    {counts && <BatchSummary counts={counts}/>}
    {counts && !preview && <p>{t('No draft changes to apply.')}</p>}
    {preview && <NativeDraftPreview key={preview.token} preview={preview} busy={busy} onApply={onApply}/>}
  </div>;
}
