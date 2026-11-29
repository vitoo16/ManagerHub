import { useTranslation } from 'react-i18next';
import { EditorNumberField } from './EditorNumberField';
import type { NumericMassField } from './numeric-mass-edit';

export interface ScalarEditorField<RecordType, Patch> extends NumericMassField<RecordType, Patch> {
  readonly min: number;
  readonly max: number;
  readonly step?: number;
  readonly suffix?: string;
}

interface Props<RecordType, Patch> {
  readonly record: RecordType;
  readonly fields: readonly ScalarEditorField<RecordType, Patch>[];
  readonly onEdit: (label: string, patch: Patch) => void;
}

export function EditorScalarFields<RecordType, Patch>({ record, fields, onEdit }: Props<RecordType, Patch>) {
  const { t } = useTranslation();
  return <div className="editor-field-grid">
    {fields.map(field => <EditorNumberField key={field.id} label={t(field.label) + (field.suffix ?? '')}
      min={field.min} max={field.max} step={field.step} value={field.read(record)} commitOnBlur
      onChange={value => onEdit(`Edit ${field.label}`, field.patch(value))}/>)}
  </div>;
}
