import { useState, type ReactNode } from 'react';
import { clampInt } from './editor-number';

interface Props {
  readonly label: ReactNode;
  readonly value: number | null | undefined;
  readonly min: number;
  readonly max: number;
  readonly step?: number;
  readonly commitOnBlur?: boolean;
  readonly onChange: (value: number) => void;
}

/** A numeric draft property. Missing native fields remain unknown and cannot be edited. */
export function EditorNumberField({ label, value, min, max, step, commitOnBlur, onChange }: Props) {
  const [editing, setEditing] = useState<{ base: number; text: string } | null>(null);
  const pending = value != null && editing?.base === value ? editing : null;

  const commitPending = () => {
    if (!editing) return;
    setEditing(null);
    if (!pending || !pending.text.trim()) return;
    const next = clampInt(pending.text, pending.base, min, max);
    if (next !== pending.base) onChange(next);
  };

  return <label className="editor-field">
    <span>{label}</span>
    <input type="number" min={min} max={max} step={step} value={pending?.text ?? value ?? ''} placeholder="—"
      disabled={value == null} onChange={event => {
        if (value == null) return;
        const text = event.currentTarget.value;
        if (commitOnBlur) setEditing({ base: value, text });
        else onChange(clampInt(text, value, min, max));
      }}
      onBlur={commitPending}
      onKeyDown={event => {
        if (!commitOnBlur) return;
        if (event.key === 'Enter') {
          event.preventDefault();
          commitPending();
        }
        if (event.key === 'Escape' && pending) {
          event.stopPropagation();
          setEditing(null);
        }
      }}/>
  </label>;
}
