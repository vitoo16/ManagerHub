import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { ScoredRole, DevelopmentRoleTarget } from '@managerhub/domain';
import { DEFAULT_ROLE_TARGET } from '../RoleTargetSelector';
import { RoleRanking } from '../player-lab/components/RoleResults';
import { RoleExplorerContent } from '../player-lab/components/FM2013RoleExplorer';
import { Button } from '@managerhub/ui';
import type { NativePlayerRecord } from './native-person-contract';
import { nativeSelection, nativeSelectionError } from './native-transport';
import '../../player-workspace.css';

export default function NativeRoleAnalysis({ id, player }: { readonly id: string; readonly player: NativePlayerRecord }) {
  const { t } = useTranslation();
  const [catalog, setCatalog] = useState(false);
  const [target, setTarget] = useState(DEFAULT_ROLE_TARGET);
  const [state, setState] = useState<{ roles: ScoredRole[] | null; error: string | null }>({ roles: null, error: null });
  const [attempt, setAttempt] = useState(0);
  const busy = state.roles === null && state.error === null && (!catalog || target.duty !== 'automatic');
  const requested = catalog ? target : null;
  useEffect(() => {
    if (requested?.duty === 'automatic') return;
    let current = true;
    void nativeSelection.roles(id, player.identity.uid, requested).then(roles => {
      if (current) setState({ roles, error: null });
    }).catch(error => {
      if (current) setState({ roles: null, error: nativeSelectionError(error) });
    });
    return () => { current = false; };
  }, [id, player.identity.uid, requested, attempt]);

  const clear = () => setState({ roles: null, error: null });
  const changeTarget = (value: DevelopmentRoleTarget) => { clear(); setTarget(value); };
  return <div className="role-results">
    <label className="player-attribute-sort"><input type="checkbox" checked={catalog} disabled={busy} onChange={event => {
      clear(); setCatalog(event.currentTarget.checked);
    }}/>{t('Explore FM2013 role and duty reference')}</label>
    {busy && <p role="status">{t('Loading native role analysis…')}</p>}
    {state.error && <div role="alert">{t(state.error)} <Button variant="quiet" type="button" onClick={() => { clear(); setAttempt(value => value + 1); }}>{t('Retry native role analysis')}</Button></div>}
    {catalog ? <RoleExplorerContent target={target} onChange={changeTarget} result={state.roles?.[0] ?? null}
      native={player.positions[target.position]} busy={busy}/> : state.roles && <RoleRanking roles={state.roles}/>}
  </div>;
}
