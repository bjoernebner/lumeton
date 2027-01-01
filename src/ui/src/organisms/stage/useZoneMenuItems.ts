import { EDIT_KEYS } from '../../lib/keyCommands';
import type { ContextMenuItem } from '../../molecules/ContextMenu';
import { commands } from '../../state/commands';
import { useActiveStage, useDeleteBlockedReason } from '../../state/useShowViews';

/**
 * The menu of a zone after `Rename`, the same wherever the zone is right-clicked. `Reset Box` only shows
 * while the stage of the show has a box for the zone; without one the zone is the whole stage.
 */
export function useZoneMenuItems(zoneId: string): ContextMenuItem[] {
  const stage = useActiveStage();
  const blocked = useDeleteBlockedReason()(zoneId);
  const drawn = stage.showSetup.zoneBoxes.some((item) => item.zoneId === zoneId);
  return [
    ...(drawn
      ? [
          {
            label: `Reset Box on ${stage.name}`,
            onSelect: () => commands.setZoneBox(zoneId, null),
          },
        ]
      : []),
    {
      label: 'Delete',
      deletes: true,
      shortcut: EDIT_KEYS.delete,
      onSelect: () => commands.removeZone(zoneId),
      disabled: blocked !== null,
      title: blocked ?? undefined,
      note: blocked ?? undefined,
    },
  ];
}
