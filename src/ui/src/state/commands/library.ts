import { libraryFolderRowKey } from '../../lib/libraryTrees';
import type { Ack, LibraryEntryKind } from '../../protocol/wireTypes';
import { sendCommand, sendFileCommand } from '../connection';
import { uuid } from '../../show/blank';
import { willOpenLibraryEffect } from '../libraryEffectOpening';
import { useUiStore } from '../uiStore';
import { activeStage } from './context';
import { withFileMode } from './fixtureTypes';

/** Shows the new entry selected in the Browser and in the settings. */
const importFileToLibrary = (kind: LibraryEntryKind, path: string, mode?: string) => {
  const body = { kind, path, ...(mode === undefined ? {} : { mode }) };
  sendFileCommand('library.importFile', body, ({ libraryEntryId }) => {
    if (libraryEntryId !== undefined)
      useUiStore.getState().revealUserLibraryEntry(kind, libraryEntryId);
  });
};

/**
 * The library holds saved states. Shows import copies and export copies, always as new entries on the top
 * level of the user library; entries are never edited in place. An entry is its file, so the name of a new
 * one gets a number where it is taken. Folders are real ones, so two cannot share a name.
 */
export const libraryCommands = {
  exportEffectToLibrary: (effectId: string) =>
    sendCommand('library.exportEffect', { id: effectId }),
  importEffectToShow: (effectId: string) =>
    sendFileCommand('library.importEffect', { id: effectId, copyId: uuid() }),
  /**
   * Opens the effect read-only in the graph. The engine's answer opens it (`onLibraryEffect` in
   * `connectToEngine.ts`).
   */
  openLibraryEffect: (effectId: string) => {
    willOpenLibraryEffect(effectId);
    sendFileCommand('library.read', { kind: 'effect', id: effectId });
  },
  /** Selects the effect in the current workspace. The Inspector shows it once the engine has sent it. */
  selectLibraryEffect: (effectId: string) => {
    useUiStore.getState().select({ kind: 'libraryEffect', effectId });
    sendFileCommand('library.read', { kind: 'effect', id: effectId });
  },
  /** Imports the open library effect, opens the copy and shows the list of the show. */
  importOpenLibraryEffect: (effectId: string) => {
    const copyId = uuid();
    sendFileCommand('library.importEffect', { id: effectId, copyId }, (ack) => {
      if (!ack.ok) return;
      const ui = useUiStore.getState();
      ui.openEffect(copyId);
      ui.showImportInBrowser('effects');
    });
  },
  /** The entry gets another id, which the next library message names (`followMovedLibraryEntries`). */
  renameLibraryEntry: (kind: LibraryEntryKind, id: string, name: string) =>
    sendCommand('library.rename', { kind, id, name }),
  /** Moves the file to the system's bin. Devices with a deleted controller profile are left without one. */
  deleteLibraryEntry: (kind: LibraryEntryKind, id: string) =>
    sendCommand('library.delete', { kind, id }),
  /** `path` comes from the listing. */
  deleteBrokenLibraryFile: (kind: LibraryEntryKind, path: string) =>
    sendCommand('library.deleteBrokenFile', { kind, path }),
  importEffectFileToLibrary: (path: string) => importFileToLibrary('effect', path),
  exportLibraryEffectToFile: (effectId: string, path: string) =>
    sendFileCommand('library.exportToFile', { kind: 'effect', id: effectId, path }),
  exportFixtureTypeToLibrary: (fixtureTypeId: string) =>
    sendCommand('library.exportFixtureType', { id: fixtureTypeId }),
  /**
   * Opens the type read-only in `patch › type`. The engine's answer opens it (`onLibraryFixtureType` in
   * `connectToEngine.ts`).
   */
  openLibraryFixtureType: (fixtureTypeId: string) =>
    sendFileCommand('library.read', { kind: 'fixtureType', id: fixtureTypeId }),
  /** Imports the type onto the active stage, opens the copy and shows the list of the stage. */
  importFixtureTypeToStage: (fixtureTypeId: string) => {
    const stage = activeStage();
    if (!stage) return;
    const copyId = uuid();
    const body = { stageId: stage.id, id: fixtureTypeId, copyId };
    sendFileCommand('library.importFixtureType', body, (ack) => {
      if (!ack.ok) return;
      const ui = useUiStore.getState();
      ui.openFixtureType(copyId);
      ui.showImportInBrowser('patch');
    });
  },
  /** The DMX mode is asked first. */
  importFixtureTypeFileToLibrary: (path: string) =>
    withFileMode(path, 'library', (mode) =>
      libraryCommands.importFixtureTypeModeToLibrary(path, mode),
    ),
  importFixtureTypeModeToLibrary: (path: string, mode: string | undefined) =>
    importFileToLibrary('fixtureType', path, mode),
  /** Reads the folders again, because the user may have changed them in a file manager. */
  listLibrary: () => sendCommand('library.list', {}),
  importControllerProfileFileToLibrary: (path: string) =>
    importFileToLibrary('controllerProfile', path),
  exportLibraryControllerProfileToFile: (profileId: string, path: string) =>
    sendFileCommand('library.exportToFile', { kind: 'controllerProfile', id: profileId, path }),
  /** Without the show setup. */
  exportStageToLibrary: (stageId: string) => sendCommand('library.exportStage', { id: stageId }),
  /** The stage plays at once, so the engine refuses while the show plays. */
  importLibraryStageToShow: (stageId: string, onAck?: (ack: Ack) => void) =>
    sendFileCommand('library.importStage', { id: stageId, copyId: uuid() }, onAck),
  /**
   * Shows the stage read-only in `patch`. The engine's answer opens it (`onLibraryStage` in
   * `connectToEngine.ts`).
   */
  openLibraryStage: (stageId: string) =>
    sendFileCommand('library.read', { kind: 'stage', id: stageId }),
  /** Imports the open library stage, which then plays, and shows the list of the show. */
  importOpenLibraryStage: (stageId: string) =>
    sendFileCommand('library.importStage', { id: stageId, copyId: uuid() }, (ack) => {
      if (!ack.ok) return;
      const ui = useUiStore.getState();
      ui.select({ kind: 'stage' }, 'patch');
      ui.showImportInBrowser('patch');
    }),
  importStageFileToLibrary: (path: string) => importFileToLibrary('stage', path),
  exportLibraryStageToFile: (stageId: string, path: string) =>
    sendFileCommand('library.exportToFile', { kind: 'stage', id: stageId, path }),
  exportLibraryFixtureTypeToFile: (fixtureTypeId: string, path: string) =>
    sendFileCommand('library.exportToFile', { kind: 'fixtureType', id: fixtureTypeId, path }),
  /** On the top level. */
  createLibraryFolder: (kind: LibraryEntryKind, name: string, onAck: (ack: Ack) => void) =>
    sendCommand('library.createFolder', { kind, name }, onAck),
  /** The entries and the open state in the Browser stay. */
  renameLibraryFolder: (kind: LibraryEntryKind, folder: string, name: string) =>
    sendCommand('library.renameFolder', { kind, folder, name }, (ack) => {
      const ui = useUiStore.getState();
      const before = libraryFolderRowKey('user', kind, folder);
      if (!ack.ok || !ui.browserExpandedRows.has(before)) return;
      ui.toggleBrowserRow(before);
      ui.expandBrowserRows([libraryFolderRowKey('user', kind, name)]);
    }),
  /** Moves the entries onto the top level and removes the folder. */
  unpackLibraryFolder: (kind: LibraryEntryKind, folder: string) =>
    sendCommand('library.unpackFolder', { kind, folder }),
  /** With everything in it. */
  deleteLibraryFolder: (kind: LibraryEntryKind, folder: string) =>
    sendCommand('library.deleteFolder', { kind, folder }),
  /** `null` is the top level. */
  moveLibraryEntries: (kind: LibraryEntryKind, ids: readonly string[], folder: string | null) =>
    sendCommand('library.moveEntries', { kind, ids: [...ids], folder }),
};
