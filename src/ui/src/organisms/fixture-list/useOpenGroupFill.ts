import { useMemo } from 'react';
import type { Stage } from '../../protocol/wireTypes';
import { fittingOnStage } from '../../show/groupFill';
import { groupTypeLabel } from '../../show/groupTypes';
import { heldOnStage } from '../../show/showLookup';
import { useEngineStore } from '../../state/connectedStores';
import { useOpenGroup, useSelection } from '../../state/useShowViews';
import { accentColorCss } from '../../theme/colorPalette';
import type { FixtureListUse, OpenGroupFill } from './fixtureListRows';

/** Null if the list fills no group, also while `assign` shows a zone. */
export function useOpenGroupFill(use: FixtureListUse, stage: Stage): OpenGroupFill | null {
  const groupsOnStages = useEngineStore((s) => s.groupsOnStages);
  const openGroup = useOpenGroup();
  const onZone = useSelection()?.kind === 'zone';
  const group = use === 'fill' && !onZone ? openGroup : undefined;
  return useMemo(() => {
    if (!group) return null;
    return {
      none: `no ${groupTypeLabel(group.content.type)} on ${stage.name}`,
      color: accentColorCss(group.color),
      held: new Set(heldOnStage(groupsOnStages, stage, group)),
      fitting: new Set(fittingOnStage(stage, group).keys()),
    };
  }, [group, stage, groupsOnStages]);
}
