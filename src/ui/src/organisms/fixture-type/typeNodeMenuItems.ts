import type { ContextMenuItem } from '../../molecules/ContextMenu';
import { rowMenu } from '../../molecules/rowMenu';
import type { FixtureType } from '../../protocol/wireTypes';
import type { FoundNode, TypeNode } from '../../show/typeTree';
import { commands } from '../../state/commands';
import { useUiStore } from '../../state/uiStore';

/** For the tree and the Inspector. `renameId` is the name field that Rename opens. */
export function typeNodeMenuItems(
  fixtureType: FixtureType,
  node: TypeNode,
  found: FoundNode,
  renameId: string,
): ContextMenuItem[] {
  const startInlineRename = useUiStore.getState().startInlineRename;
  return rowMenu({
    duplicate:
      found.kind === 'part'
        ? () => commands.duplicateFixtureTypePart(fixtureType.id, found.part.id)
        : undefined,
    duplicateByKey: true,
    extras:
      found.kind === 'part' || found.capability.kind === 'custom'
        ? [{ label: 'Rename', onSelect: () => startInlineRename(renameId) }]
        : [],
    remove: () => commands.removeTypeNode(fixtureType.id, node),
    removeByKey: true,
  });
}
