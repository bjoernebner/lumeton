import type { ContextMenuItem } from '../../molecules/ContextMenu';
import { pickedMembers } from '../../show/groupFill';
import type { Picked } from '../../show/lampPick';
import { groupsOnStageOf, zoneAssignmentOf } from '../../show/zones';
import { commands } from '../../state/commands';
import { useEngineStore } from '../../state/connectedStores';
import { useActiveStage, useOpenGroup, useSelection } from '../../state/useShowViews';

/**
 * The menu in `assign` while the open group holds a zone. It takes the capabilities of the picks out of the
 * group on this stage, or brings them back once all of them are out. There is no entry if the group reaches
 * none of them, nor while a zone is selected, because several groups may hold it.
 */
export function useZoneGroupMenuItems(): (picks: readonly Picked[]) => ContextMenuItem[] {
  const stage = useActiveStage();
  const openGroup = useOpenGroup();
  const onZone = useSelection()?.kind === 'zone';
  const groupsOnStages = useEngineStore((s) => s.groupsOnStages);
  const group = !onZone && openGroup?.holds.kind === 'zone' ? openGroup : null;
  const inZone = groupsOnStageOf(groupsOnStages, stage.id)?.zoneGroups.find(
    (item) => item.groupId === group?.id,
  );
  return (picks) => {
    if (!group || !inZone) return [];
    const instanceIds = pickedMembers(stage, group, picks)
      .map((member) => member.id)
      .filter((id) => inZone.instanceIds.includes(id));
    if (instanceIds.length === 0) return [];
    const excluded = zoneAssignmentOf(stage, group.id)?.excluded ?? [];
    const allOut = instanceIds.every((id) => excluded.includes(id));
    return [
      {
        label: allOut ? `Take into ${group.name}` : `Leave Out of ${group.name}`,
        title: `Only on ${stage.name}`,
        onSelect: () => commands.setExcludedFromGroup(group.id, instanceIds, !allOut),
      },
    ];
  };
}
