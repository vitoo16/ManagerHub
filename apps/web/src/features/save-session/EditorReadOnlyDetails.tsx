import { useTranslation } from 'react-i18next';
import type { ReactNode } from 'react';

export function EditorReadOnlyDetails({ fields }: {
  readonly fields: readonly [label: string, value: ReactNode][];
}) {
  const { t } = useTranslation();
  return <dl className="editor-profile-grid">
    {fields.map(([label, value]) => <div key={label}><dt>{t(label)}</dt><dd>{value ?? '—'}</dd></div>)}
  </dl>;
}
