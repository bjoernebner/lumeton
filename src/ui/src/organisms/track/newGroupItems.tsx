import { TypeSymbol } from '../../atoms/TypeSymbol';
import type { ContextMenuItem } from '../../molecules/ContextMenu';
import { GROUP_TYPES, groupMayHoldZone, groupTypeLabel } from '../../show/groupTypes';
import { commands } from '../../state/commands';

/**
 * One entry per type, which cannot be changed later. Dim, Color and Motion start in the zone `All`, so they
 * play at once; Generic and Scene need a grid.
 */
export const newGroupItems = (): ContextMenuItem[] =>
  GROUP_TYPES.map((type) => {
    const holds = groupMayHoldZone(type) ? 'zone' : 'grid';
    return {
      label: groupTypeLabel(type),
      icon: <TypeSymbol type={type} decorative />,
      title:
        holds === 'zone'
          ? 'Plays everything of its kind in the zone All on every stage; its clips run through the room in meters'
          : 'You fill its grid on each stage; its clips run over columns and rows',
      onSelect: () => commands.addGroup(type, holds),
    };
  });
