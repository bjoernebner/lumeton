import { useLayoutEffect } from 'react';
import { libraryFolderRowKey, libraryTreeOf, placedEntries } from '../../lib/libraryTrees';
import { textMatches } from '../../lib/textMatches';
import type { BrowserLibraryKind } from '../../lib/libraryTrees';
import type { LibraryEntry } from '../../protocol/wireTypes';
import { useEngineStore } from '../../state/connectedStores';
import {
  BROWSER_OF_KIND,
  type BrowserList,
  type BrowserSectionKind,
} from '../../state/uiSlices/browserSlice';
import { useUiStore } from '../../state/uiStore';

const SECTION_OF_KIND: Record<BrowserLibraryKind, BrowserSectionKind> = {
  effect: 'effects',
  fixtureType: 'types',
  stage: 'stages',
};

/**
 * Makes sure that an open name field is visible: switches the source, unfolds the section, clears search and
 * filter and opens the folder as needed.
 */
export function useNameFieldInView(
  kind: BrowserLibraryKind,
  {
    inShow,
    passes,
    search,
    narrowed,
    clear,
  }: {
    /** `hidden` when search or filter hide the row, null when the show does not have it. */
    inShow: (id: string) => 'shown' | 'hidden' | null;
    /** The filter, if there is one. */
    passes?: (entry: LibraryEntry) => boolean;
    search: string;
    /** Whether the filter is active. */
    narrowed: boolean;
    /** Clears search and filter. */
    clear: () => void;
  },
) {
  const browser = BROWSER_OF_KIND[kind];
  const id = useUiStore((s) => s.inlineRenameId);
  const namingFolder = useUiStore((s) => s.newLibraryFolderKind === kind);
  const shown = useUiStore((s) => s.browserLists[browser]);
  const setBrowserList = useUiStore((s) => s.setBrowserList);
  const expandBrowserRows = useUiStore((s) => s.expandBrowserRows);
  const unfoldBrowserSection = useUiStore((s) => s.unfoldBrowserSection);
  const userTree = useEngineStore((s) => libraryTreeOf(s.libraryUser, kind));

  const inUser = id === null ? undefined : placedEntries(userTree).find((p) => p.entry.id === id);
  const showState = id === null ? null : inShow(id);
  const holder: BrowserList | null = namingFolder
    ? 'user'
    : showState
      ? 'show'
      : inUser
        ? 'user'
        : null;
  const hidden = namingFolder
    ? search !== '' || narrowed
    : showState === 'hidden' ||
      (inUser !== undefined &&
        !(textMatches(search, inUser.entry.name) && (passes?.(inUser.entry) ?? true)));
  const folderKey = inUser?.folder ? libraryFolderRowKey('user', kind, inUser.folder) : null;

  useLayoutEffect(() => {
    if (holder && holder !== shown) setBrowserList(browser, holder);
    if (holder) unfoldBrowserSection(SECTION_OF_KIND[kind]);
    if (hidden) clear();
    if (folderKey) expandBrowserRows([folderKey]);
  }, [
    holder,
    shown,
    hidden,
    folderKey,
    browser,
    kind,
    setBrowserList,
    unfoldBrowserSection,
    expandBrowserRows,
    clear,
  ]);
}
