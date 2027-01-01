import { desktopOnly } from '../../lib/desktopApp';
import type { AddAction } from '../../molecules/AddButton';
import { importFromFile } from '../../state/fileDialogs';
import type { BrowserLibraryKind } from '../../lib/libraryTrees';
import { useUiStore } from '../../state/uiStore';

/** A folder, or an entry from a file. */
export function userLibraryAdd(kind: BrowserLibraryKind): AddAction {
  return {
    items: [
      { label: 'Folder', onSelect: () => useUiStore.getState().nameNewLibraryFolder(kind) },
      {
        label: 'From File…',
        startsPart: true,
        disabled: desktopOnly !== undefined,
        title: desktopOnly,
        onSelect: () => void importFromFile(kind, 'library'),
      },
    ],
  };
}
