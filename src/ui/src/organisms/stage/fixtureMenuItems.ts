import type { ContextMenuItem } from '../../molecules/ContextMenu';
import { rowMenu } from '../../molecules/rowMenu';
import { commands } from '../../state/commands';

/** For whole fixtures in `patch`. Delete is disabled while `removeBlockedBy` gives a reason. */
export function fixtureMenuItems(
  fixtureIds: readonly string[],
  removeBlockedBy: string | null,
): ContextMenuItem[] {
  return rowMenu({
    duplicate: () => commands.duplicateFixtures(fixtureIds),
    remove: () => commands.removeFixtures(fixtureIds),
    removeBlockedBy,
    removeByKey: true,
    duplicateByKey: true,
  });
}
