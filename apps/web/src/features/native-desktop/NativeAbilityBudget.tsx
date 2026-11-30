import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '@managerhub/ui';
import { AbilityBudgetView } from '../AbilityBudgetView';
import type { NativeAbilityBudget as Budget, NativeAbilitySnapshot } from './native-ability-contract';
import { nativeSelection, nativeSelectionError } from './native-transport';

const rows = [
  ['Actual CA', 'ca'], ['Actual PA', 'pa'], ['Advisory RCA (research profile)', 'advisoryRca'],
  ['Remaining potential (PA − CA)', 'remainingPotential']
] as const;

function value(snapshot: NativeAbilitySnapshot, key: typeof rows[number][1]) {
  const result = snapshot[key];
  if (result === null) return '—';
  return key === 'advisoryRca' && snapshot.rcaDiagnostics.selectedPosition ? `${result} (${snapshot.rcaDiagnostics.selectedPosition})` : result;
}

export default function NativeAbilityBudget({ id, uid, previewToken }: {
  readonly id: string; readonly uid: number; readonly previewToken: string | null;
}) {
  const { t } = useTranslation();
  const [state, setState] = useState<{ result: Budget | null; error: string | null }>({ result: null, error: null });
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    let current = true;
    void nativeSelection.abilityBudget(id, uid, previewToken).then(result => {
      if (current) setState({ result, error: null });
    }).catch(error => { if (current) setState({ result: null, error: nativeSelectionError(error) }); });
    return () => { current = false; };
  }, [id, uid, previewToken, attempt]);
  const result = state.result?.id === id && state.result.uid === uid && state.result.previewToken === previewToken ? state.result : null;
  if (state.error) return <p role="alert">{t(state.error)} <Button variant="quiet" onClick={() => {
    setState({ result: null, error: null }); setAttempt(value => value + 1);
  }}>{t('Retry native ability diagnostics')}</Button></p>;
  if (!result) return <p role="status">{t('Loading native ability diagnostics…')}</p>;
  const draft = result.draft ?? result.source;
  const columns = [result.source, draft, ...(result.proposed ? [result.proposed] : [])];
  const budget = result.proposed ?? draft;
  return <section aria-label={t('Native ability diagnostics')}>
    <AbilityBudgetView budget={budget} editor comparison={<>
      <div className="native-save-selection__table"><table className="save-db-table" aria-label={t('Native ability diagnostics')}>
        <thead><tr><th scope="col">{t('Ability')}</th><th scope="col">{t('Source value')}</th><th scope="col">{t('Draft value')}</th>
          {result.proposed && <th scope="col">{t('Proposed value')}</th>}</tr></thead>
        <tbody>{rows.map(([label, key]) => <tr key={key}><th scope="row">{t(label)}</th>
          {columns.map((snapshot, index) => <td key={['source', 'draft', 'proposed'][index]}>{value(snapshot, key)}</td>)}</tr>)}</tbody>
      </table></div>
      <p className="module-disclaimer">{t(result.proposed ? 'RCA diagnostics reflect the proposed values.' : 'RCA diagnostics reflect the current draft values.')}</p>
    </>}/>
  </section>;
}
