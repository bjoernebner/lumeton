import { useMemo } from 'react';
import { heldLamps } from '../../show/groupFill';
import type { Picked } from '../../show/lampPick';
import { heldOnStage } from '../../show/showLookup';
import { useEngineStore } from '../../state/connectedStores';
import { useUiStore } from '../../state/uiStore';
import { useActiveStage, useAllGroups, useSelection } from '../../state/useShowViews';

/**
 * The lamps of the group chosen in `monitor`, shown as picked on the stage and in the fixture list. Null
 * without a chosen group and in every other mode.
 */
export function useChosenGroupLamps(): readonly Picked[] | null {
  const monitor = useUiStore((s) => s.workspace === 'monitor');
  const selection = useSelection();
  const groupId = selection?.kind === 'group' ? selection.groupId : null;
  const stage = useActiveStage();
  const groupsOnStages = useEngineStore((s) => s.groupsOnStages);
  const groups = useAllGroups();
  return useMemo(() => {
    const group = monitor && groupId ? groups.find((item) => item.id === groupId) : undefined;
    if (!group) return null;
    return heldLamps(stage, group, new Set(heldOnStage(groupsOnStages, stage, group)));
  }, [monitor, groupId, groups, stage, groupsOnStages]);
}
