import ArtifactBackupControls from '../../native-desktop/ArtifactBackupControls';
import { memo, useCallback, useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import {
  decodeSavedSquadPlans, makeSavedSquadPlans, restoreSavedSquadPlans,
  squadPlanStorageKey, SAVED_SQUAD_PLAN_STORAGE_PREFIX,
  type PlayerDataset, type SquadPlans, type SquadPlanKey
} from '@managerhub/domain';
import { Button, Icon } from '@managerhub/ui';

import type { NativeSourceSelection } from '../../native-desktop/native-contract';
import { artifactRestoreNotice,LEGACY_ARTIFACT_CONFIRM } from '../../native-desktop/native-artifact-storage';
import { forgetNativeSquadPlans, restoreNativeSquadPlans, saveNativeSquadPlans } from '../../native-desktop/native-squad-storage';

type Props = ({dataset:PlayerDataset;native?:never}|{native:NativeSourceSelection;dataset?:never}) & {
  plans: SquadPlans;
  active: SquadPlanKey;
  disabled?:boolean;
  onRestore: (plans: SquadPlans, active: SquadPlanKey) => void;
};

/** Explicit user actions only. No automatic persistence or silent cross-career restore. */
function SquadPlanLibraryControls({ dataset, native, plans, active, onRestore, disabled=false }: Props) {
  const { t } = useTranslation();
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [confirmForget, setConfirmForget] = useState(false);
  const mounted=useRef(false);
  const current=useRef({id:native?.id,plans,active});
  current.current={id:native?.id,plans,active};
  useEffect(()=>{mounted.current=true;return()=>{mounted.current=false;};},[]);
  const isCurrent=useCallback(()=>mounted.current&&current.current.id===native?.id,[native?.id]);

  const save = useCallback(async () => {
    setBusy(true); setNotice(null); setConfirmForget(false);
    try {
      if(native) {
        await saveNativeSquadPlans(native,plans,active,isCurrent);
        if(isCurrent())setNotice('Plans A and B saved on this device for this exact save and club.');
        return;
      }
      const record = await makeSavedSquadPlans(dataset!, plans, active);
      localStorage.setItem(SAVED_SQUAD_PLAN_STORAGE_PREFIX + record.datasetSha256, JSON.stringify(record));
      setNotice('Plans A and B saved for this exact player export on this browser.');
    } catch {
      setNotice(native?'Could not save these plans. Check conflicting locks, current source, or device storage.':'Could not save these plans. Check conflicting locks or browser storage permissions.');
    } finally { setBusy(false); }
  }, [dataset,native,plans,active,isCurrent]);

  const restore = useCallback(async () => {
    setBusy(true); setNotice(null); setConfirmForget(false);
    try {
      if(native) {
        const restored=await restoreNativeSquadPlans(native,isCurrent,()=>window.confirm(t(LEGACY_ARTIFACT_CONFIRM)));
        if(!isCurrent()||current.current.plans!==plans||current.current.active!==active)return;
        if(!restored){setNotice('No saved plans found for this exact save and club.');return;}
        onRestore(restored.plans,restored.active);
        setNotice('Plans A and B restored from this device.');
        return;
      }
      const key = await squadPlanStorageKey(dataset!);
      const saved = localStorage.getItem(key);
      if (saved === null) {
        setNotice('No saved plans found for this exact player export.');
        return;
      }
      const restored = await restoreSavedSquadPlans(decodeSavedSquadPlans(saved), dataset!);
      onRestore(restored.plans, restored.active);
      setNotice('Plans A and B restored from this browser.');
    } catch(error) {
      if(isCurrent())setNotice(artifactRestoreNotice(error,'Saved plans could not be validated. Your current plans were not changed.'));
    } finally { setBusy(false); }
  }, [dataset,native,onRestore,plans,active,isCurrent,t]);

  const forget = useCallback(async () => {
    setBusy(true); setNotice(null);
    try {
      if(native) {
        await forgetNativeSquadPlans(native,isCurrent);
        if(isCurrent())setNotice('Saved plans for this save and club were removed. Current session plans remain unchanged.');
        return;
      }
      const key = await squadPlanStorageKey(dataset!);
      localStorage.removeItem(key);
      setNotice('Saved plans for this player export were removed. Current session plans remain unchanged.');
    } catch {
      setNotice(native?'Could not remove saved plans from device storage.':'Could not remove saved plans from browser storage.');
    } finally {
      setBusy(false); setConfirmForget(false);
    }
  }, [dataset,native,isCurrent]);

  return <section className="squad-plan-library" aria-label={t('Saved squad plans')}>
    <div className="squad-plan-library__intro">
      <strong><Icon name="database" size={16}/> {t('Save and restore your plans')}</strong>
      <p>{t(native?'Keep both plans on this device, tied to this exact save and club. Only constraints are stored. Nothing is uploaded or saved automatically.':'Keep both lineups on this browser, tied to this exact imported player list. Nothing is uploaded or saved automatically.')}</p>
    </div>
    <div className="squad-plan-library__actions">
      <Button disabled={busy||disabled} onClick={() => void save()}>{t('Save plans locally')}</Button>
      <Button variant="quiet" disabled={busy||disabled} onClick={() => void restore()}>{t('Restore saved plans')}</Button>
      {confirmForget ? <>
        <Button variant="danger" disabled={busy||disabled} onClick={() => void forget()}>{t('Confirm forget plans')}</Button>
        <Button variant="quiet" disabled={busy||disabled} onClick={() => setConfirmForget(false)}>{t('Cancel')}</Button>
      </> : <Button variant="quiet" disabled={busy||disabled} onClick={() => { setConfirmForget(true); setNotice(null); }}>{t('Forget saved plans')}</Button>}
    </div>
    <ArtifactBackupControls kind="squad_plans" native={native} dataset={dataset} disabled={busy||disabled} onBusyChange={setBusy}/>
    {notice && <p className="squad-plan-library__notice" role="status" aria-live="polite">{t(notice)}</p>}
  </section>;
}

export default memo(SquadPlanLibraryControls);
