import { EDIT_KEYS } from '../../lib/keyCommands';
import { ContextMenu, type ContextMenuItem } from '../../molecules/ContextMenu';
import type { Group } from '../../protocol/wireTypes';
import { groupGridOf } from '../../show/showLookup';
import { commands } from '../../state/commands';
import { useUiStore } from '../../state/uiStore';
import { useActiveStage, useDeleteBlockedReason } from '../../state/useShowViews';

/** The context menu of a group, the same everywhere. */
export function GroupMenu({
  group,
  at,
  renameId,
  onClose,
}: {
  group: Group;
  at: { x: number; y: number };
  /** The name field that Rename opens. */
  renameId: string;
  onClose: () => void;
}) {
  const items = useGroupMenuItems(group, renameId);
  return (
    <ContextMenu
      x={at.x}
      y={at.y}
      onClose={onClose}
      color={{
        value: group.color,
        onPick: (color) => commands.setGroupColor(group.id, color),
      }}
      items={items}
    />
  );
}

function useGroupMenuItems(group: Group, renameId: string): ContextMenuItem[] {
  const blocked = useDeleteBlockedReason()(group.id);
  const stage = useActiveStage();
  const openGroup = useUiStore((s) => s.openGroup);
  const startInlineRename = useUiStore((s) => s.startInlineRename);
  const openHere = useUiStore((s) => s.workspace === 'assign' && s.openGroupId === group.id);
  const filled = groupGridOf(stage, group.id)?.cells.some((cell) => cell !== null) ?? false;
  return [
    ...(openHere ? [] : [{ label: 'Open in Assign', onSelect: () => openGroup(group.id) }]),
    { label: 'Rename', onSelect: () => startInlineRename(renameId) },
    ...(filled
      ? [{ label: `Empty on ${stage.name}`, onSelect: () => commands.clearGroup(group.id) }]
      : []),
    {
      label: 'Delete',
      deletes: true,
      shortcut: EDIT_KEYS.delete,
      disabled: blocked !== null,
      title: blocked ?? undefined,
      onSelect: () => commands.removeGroup(group.id),
    },
  ];
}
