import type { LibrarySource } from '../../lib/libraryTrees';
import type { LibraryEntryKind } from '../../protocol/wireTypes';
import type { UiSlice } from '../uiStore';
import { NO_KEYS } from './curvesSlice';

/** The devices, then one page per kind of library entry. */
export type SettingsPage =
  'dmx' | 'midi' | 'effects' | 'fixtureTypes' | 'stages' | 'controllerProfiles';

const SETTINGS_PAGE_OF_KIND: Record<LibraryEntryKind, SettingsPage> = {
  effect: 'effects',
  fixtureType: 'fixtureTypes',
  stage: 'stages',
  controllerProfile: 'controllerProfiles',
};

type HelpDialog = 'keyboardShortcuts' | 'about';

export interface SettingsSlice {
  /** The settings open there again. */
  settingsPage: SettingsPage;
  settingsLibrarySources: Readonly<Record<LibraryEntryKind, LibrarySource>>;
  helpDialog: HelpDialog | null;

  /** Without `page` it is the last one. */
  openSettings: (page?: SettingsPage) => void;
  setSettingsPage: (page: SettingsPage) => void;
  setSettingsLibrarySource: (kind: LibraryEntryKind, source: LibrarySource) => void;
  openLibraryEntryInSettings: (kind: LibraryEntryKind, source: LibrarySource, id: string) => void;
  showHelp: (dialog: HelpDialog | null) => void;
}

export const createSettingsSlice: UiSlice<SettingsSlice> = (set) => ({
  settingsPage: 'dmx',
  settingsLibrarySources: {
    effect: 'factory',
    fixtureType: 'factory',
    stage: 'factory',
    controllerProfile: 'factory',
  },
  helpDialog: null,

  openSettings: (page) =>
    set((s) => ({ workspace: 'settings', settingsPage: page ?? s.settingsPage, ...NO_KEYS })),
  setSettingsPage: (page) => set({ settingsPage: page }),
  setSettingsLibrarySource: (kind, source) =>
    set((s) => ({ settingsLibrarySources: { ...s.settingsLibrarySources, [kind]: source } })),
  openLibraryEntryInSettings: (kind, source, id) =>
    set((s) => ({
      workspace: 'settings',
      settingsPage: SETTINGS_PAGE_OF_KIND[kind],
      settingsLibrarySources: { ...s.settingsLibrarySources, [kind]: source },
      pickedLibraryEntryId: id,
      ...NO_KEYS,
    })),
  showHelp: (dialog) => set({ helpDialog: dialog }),
});
