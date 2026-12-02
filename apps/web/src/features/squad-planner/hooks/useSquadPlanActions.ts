import { useCallback, useMemo, type Dispatch, type SetStateAction } from 'react';
import { FORMATIONS, type FormationId, type SquadPlanConfig, type SquadPlanKey, type SquadPlans } from '@managerhub/domain';
export function useSquadPlanActions({setPlans, active, setActive}: {setPlans: Dispatch<SetStateAction<SquadPlans>>; active: SquadPlanKey; setActive: Dispatch<SetStateAction<SquadPlanKey>>}) {
  const update = useCallback((change: (current: SquadPlanConfig) => SquadPlanConfig) => {
    setPlans(previous => ({ ...previous, [active]: change(previous[active]) }));
  }, [active, setPlans]);

  const changeFormation = useCallback((next: FormationId) => update(current => {
    const valid = new Set(FORMATIONS[next].map(slot => slot.id));
    const lockedSlots = Object.fromEntries(Object.entries(current.lockedSlots).filter(([slot]) => valid.has(slot)));
    return { ...current, formation: next, lockedSlots };
  }), [update]);

  const onPin = useCallback((slotId: string, playerId: string | null) => update(current => {
    const lockedSlots = { ...current.lockedSlots };
    if (playerId) lockedSlots[slotId] = playerId;
    else delete lockedSlots[slotId];
    return { ...current, lockedSlots };
  }), [update]);

  const onExclude = useCallback((playerId: string, excluded: boolean) => update(current => ({
    ...current,
    excludedPlayerIds: excluded
      ? [...new Set([...current.excludedPlayerIds, playerId])]
      : current.excludedPlayerIds.filter(id => id !== playerId)
  })), [update]);

  const reset = useCallback(
    () => update(current => ({ ...current, lockedSlots: {}, excludedPlayerIds: [] })),
    [update]
  );

  const onCopyPlanAtoB = useCallback(() => {
    setPlans(previous => ({
      ...previous,
      B: {
        formation: previous.A.formation,
        lockedSlots: { ...previous.A.lockedSlots },
        excludedPlayerIds: [...previous.A.excludedPlayerIds]
      }
    }));
    setActive('B');
  }, [setPlans, setActive]);

  return useMemo(() => ({changeFormation, onPin, onExclude, reset, onCopyPlanAtoB}),
    [changeFormation, onPin, onExclude, reset, onCopyPlanAtoB]);
}
