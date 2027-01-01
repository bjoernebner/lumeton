import { desktopOnly } from '../lib/desktopApp';
import { EDIT_KEYS } from '../lib/keyCommands';
import type { ContextMenuItem } from './ContextMenu';

/**
 * The context menu of a list row in a fixed order. Missing actions are left out, but Duplicate and Delete
 * stay visible with the reason in `duplicateBlockedBy` or `removeBlockedBy`. `removeByKey` and
 * `duplicateByKey` print the shortcut where it works.
 */
export function rowMenu({
  duplicate,
  duplicateBlockedBy = null,
  exportToLibrary,
  importTo,
  exportToFile,
  extras = [],
  remove,
  removeBlockedBy = null,
  removeByKey = false,
  duplicateByKey = false,
}: {
  duplicate?: () => void;
  duplicateBlockedBy?: string | null;
  exportToLibrary?: () => void;
  /** A library entry is copied to the show, a fixture type to the active stage. `blockedBy` disables it. */
  importTo?: { owner: 'Show' | 'Stage'; onSelect: () => void; blockedBy?: string | null };
  exportToFile?: () => void;
  extras?: readonly ContextMenuItem[];
  remove?: () => void;
  removeBlockedBy?: string | null;
  removeByKey?: boolean;
  duplicateByKey?: boolean;
}): ContextMenuItem[] {
  const items: ContextMenuItem[] = [];
  if (duplicate) {
    items.push({
      label: 'Duplicate',
      onSelect: duplicate,
      disabled: duplicateBlockedBy !== null,
      title: duplicateBlockedBy ?? undefined,
      shortcut: duplicateByKey ? EDIT_KEYS.duplicate : undefined,
    });
  }
  if (exportToLibrary) items.push({ label: 'Export to Library', onSelect: exportToLibrary });
  if (importTo) {
    items.push({
      label: `Import to ${importTo.owner}`,
      onSelect: importTo.onSelect,
      disabled: (importTo.blockedBy ?? null) !== null,
      title: importTo.blockedBy ?? undefined,
    });
  }
  if (exportToFile) {
    items.push({
      label: 'Export to File…',
      onSelect: exportToFile,
      disabled: desktopOnly !== undefined,
      title: desktopOnly,
    });
  }
  items.push(...extras);
  if (remove) {
    items.push({
      label: 'Delete',
      deletes: true,
      onSelect: remove,
      disabled: removeBlockedBy !== null,
      title: removeBlockedBy ?? undefined,
      shortcut: removeByKey ? EDIT_KEYS.delete : undefined,
    });
  }
  return items;
}
