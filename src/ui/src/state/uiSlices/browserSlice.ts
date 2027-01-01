import type { BrowserLibraryKind } from '../../lib/libraryTrees';
import { toggled } from '../../lib/toggled';
import type {
  EffectPreviewSource,
  Form,
  FixtureFileMode,
  LibraryEntryKind,
} from '../../protocol/wireTypes';
import type { SourceType } from '../../show/clipContent';
import type { UiSlice } from '../uiStore';

/** Without a tick, a sort lets everything through. */
export interface EffectFilter {
  kinds: readonly SourceType[];
  forms: readonly Form[];
}

export const NO_FILTER: EffectFilter = { kinds: [], forms: [] };

export type BrowserSectionKind = 'effects' | 'stages' | 'types' | 'groups' | 'zones';

/** The Browsers that can also show a library. */
type BrowserWithLibrary = 'effects' | 'patch';
/** What the show holds, or one of the libraries. */
export type BrowserList = 'show' | 'factory' | 'user';

export const BROWSER_OF_KIND: Record<BrowserLibraryKind, BrowserWithLibrary> = {
  effect: 'effects',
  fixtureType: 'patch',
  stage: 'patch',
};

/** Asked before a fixture file is imported. */
interface FileModeChoice {
  readonly path: string;
  readonly modes: readonly FixtureFileMode[];
  /** The active stage, or the user library. */
  readonly to: 'show' | 'library';
}

export interface BrowserSlice {
  effectFilter: EffectFilter;
  browserLists: Readonly<Record<BrowserWithLibrary, BrowserList>>;
  foldedBrowserSections: ReadonlySet<BrowserSectionKind>;
  browserExpandedRows: ReadonlySet<string>;
  /** By the key of the list. */
  browserScrollTops: Readonly<Record<string, number>>;
  /** Not a real selection: the Inspector and other workspaces ignore it. */
  pickedLibraryEntryId: string | null;
  /**
   * The kind whose list shows the name field of a new folder, or null. The folder is made when the field
   * closes.
   */
  newLibraryFolderKind: BrowserLibraryKind | null;
  /** The effect row under the pointer, for the preview. */
  hoveredEffect: EffectPreviewSource | null;
  /** Null while no question is open. */
  fileModeChoice: FileModeChoice | null;
  /** Each new import clears the search of the Browser. */
  importsShown: number;

  setEffectFilter: (filter: EffectFilter) => void;
  setBrowserList: (browser: BrowserWithLibrary, list: BrowserList) => void;
  /** Shows the list of the show and clears the search. */
  showImportInBrowser: (browser: BrowserWithLibrary) => void;
  toggleBrowserSection: (kind: BrowserSectionKind) => void;
  unfoldBrowserSection: (kind: BrowserSectionKind) => void;
  toggleBrowserRow: (rowKey: string) => void;
  expandBrowserRows: (rowKeys: readonly string[]) => void;
  foldBrowserRows: (rowKeys: readonly string[]) => void;
  setBrowserScrollTop: (listKey: string, top: number) => void;
  pickLibraryEntry: (id: string | null) => void;
  /** Selects a new entry in the Browser and in the settings. */
  revealUserLibraryEntry: (kind: LibraryEntryKind, id: string) => void;
  /** Null closes it. */
  nameNewLibraryFolder: (kind: BrowserLibraryKind | null) => void;
  setHoveredEffect: (source: EffectPreviewSource | null) => void;
  /** Null closes the question. */
  askFileMode: (choice: FileModeChoice | null) => void;
}

export const createBrowserSlice: UiSlice<BrowserSlice> = (set) => ({
  effectFilter: NO_FILTER,
  browserLists: { effects: 'show', patch: 'show' },
  foldedBrowserSections: new Set(),
  browserExpandedRows: new Set(),
  browserScrollTops: {},
  pickedLibraryEntryId: null,
  newLibraryFolderKind: null,
  hoveredEffect: null,
  fileModeChoice: null,
  importsShown: 0,

  setEffectFilter: (filter) => set({ effectFilter: filter }),
  setBrowserList: (browser, list) =>
    set((s) => ({ browserLists: { ...s.browserLists, [browser]: list } })),
  showImportInBrowser: (browser) =>
    set((s) => ({
      browserLists: { ...s.browserLists, [browser]: 'show' },
      importsShown: s.importsShown + 1,
    })),
  toggleBrowserSection: (kind) =>
    set((s) => ({ foldedBrowserSections: toggled(s.foldedBrowserSections, kind) })),
  unfoldBrowserSection: (kind) =>
    set((s) =>
      s.foldedBrowserSections.has(kind)
        ? { foldedBrowserSections: toggled(s.foldedBrowserSections, kind) }
        : {},
    ),
  toggleBrowserRow: (rowKey) =>
    set((s) => ({ browserExpandedRows: toggled(s.browserExpandedRows, rowKey) })),
  expandBrowserRows: (rowKeys) =>
    set((s) => {
      if (rowKeys.every((key) => s.browserExpandedRows.has(key))) return {};
      return { browserExpandedRows: new Set([...s.browserExpandedRows, ...rowKeys]) };
    }),
  foldBrowserRows: (rowKeys) =>
    set((s) => {
      if (!rowKeys.some((key) => s.browserExpandedRows.has(key))) return {};
      const next = new Set(s.browserExpandedRows);
      for (const key of rowKeys) next.delete(key);
      return { browserExpandedRows: next };
    }),
  setBrowserScrollTop: (listKey, top) =>
    set((s) => ({ browserScrollTops: { ...s.browserScrollTops, [listKey]: top } })),
  pickLibraryEntry: (id) => set({ pickedLibraryEntryId: id }),
  revealUserLibraryEntry: (kind, id) =>
    set((s) => ({
      browserLists:
        kind === 'controllerProfile'
          ? s.browserLists
          : { ...s.browserLists, [BROWSER_OF_KIND[kind]]: 'user' },
      settingsLibrarySources: { ...s.settingsLibrarySources, [kind]: 'user' },
      pickedLibraryEntryId: id,
    })),
  nameNewLibraryFolder: (kind) => set({ newLibraryFolderKind: kind }),
  setHoveredEffect: (source) => set({ hoveredEffect: source }),
  askFileMode: (choice) => set({ fileModeChoice: choice }),
});
