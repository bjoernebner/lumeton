import { EDIT_KEYS } from '../../lib/keyCommands';
import type { ContextMenuItem } from '../../molecules/ContextMenu';
import type { Catalog, Effect } from '../../protocol/wireTypes';
import { commands } from '../../state/commands';
import { useUiStore } from '../../state/uiStore';
import { duplicateNodes } from './addNodeCopies';

/** For the graph and the Inspector. The entries are disabled if nothing in the selection can be removed. */
export function graphNodeMenuItems(
  effect: Effect,
  catalog: Catalog,
  removable: readonly string[],
): ContextMenuItem[] {
  const disabled = removable.length === 0;
  const remove = () => {
    commands.removeGraphNodes(effect.id, removable);
    useUiStore.getState().selectGraphNodes([]);
  };
  return [
    {
      label: 'Copy',
      shortcut: EDIT_KEYS.copy,
      disabled,
      onSelect: () => commands.copyGraphNodes(effect, removable),
    },
    {
      label: 'Cut',
      shortcut: EDIT_KEYS.cut,
      disabled,
      onSelect: () => {
        commands.copyGraphNodes(effect, removable);
        remove();
      },
    },
    {
      label: 'Duplicate',
      shortcut: EDIT_KEYS.duplicate,
      disabled,
      onSelect: () => duplicateNodes(effect, catalog, removable),
    },
    { label: 'Delete', deletes: true, shortcut: EDIT_KEYS.delete, disabled, onSelect: remove },
  ];
}
