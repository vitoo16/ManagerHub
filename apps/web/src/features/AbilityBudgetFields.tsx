import { inspectAbilityBudget, type AbilityVisibility, type RcaPlayerInput } from '@managerhub/domain';
import { AbilityBudgetView } from './AbilityBudgetView';
export { RcaModelDisclosure } from './AbilityBudgetView';

export function AbilityBudgetFields({ edition, build, ca, pa, playerContext = null, editor = false, visibility }: {
  readonly visibility: AbilityVisibility;
  readonly edition: string | null;
  readonly build: string | null;
  readonly ca: number | null | undefined;
  readonly pa: number | null | undefined;
  readonly playerContext?: (Omit<RcaPlayerInput, 'actualCa' | 'potentialAbility'> & {
    readonly draftCa?: true;
    readonly draftPa?: true;
  }) | null;
  readonly editor?: boolean;
}) {
  if (visibility !== 'editor') return null;
  const budget = inspectAbilityBudget(edition, build, ca, pa, visibility, playerContext);
  return <AbilityBudgetView budget={budget} ca={ca} pa={pa} editor={editor} draftCa={playerContext?.draftCa} draftPa={playerContext?.draftPa}/>;
}
