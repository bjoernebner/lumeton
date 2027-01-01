import type { Ack } from '../protocol/wireTypes';
import { commands } from './commands';
import { engineState } from './commands/context';
import { reportDesktop, shellReason } from './reportDesktop';
import { askBeforeLeaving } from './unsavedChanges';
import { useUiStore } from './uiStore';

/** Puts an error of the desktop shell into the Log and marks the line. */
function reportFileAction(message: string, error?: unknown) {
  useUiStore.getState().revealLogLine(reportDesktop(message, error));
}

export async function openShowWithDialog(): Promise<void> {
  const api = window.lumetonDesktop;
  // In a browser these actions are disabled (`desktopOnly`).
  if (!api) return;
  try {
    const path = await api.pickOpenFile('show');
    if (path == null) return;
    askBeforeLeaving('open', () => commands.openShow(path));
  } catch (err) {
    reportFileAction('Could not open show', err);
  }
}

export type SaveOutcome =
  | { readonly kind: 'saved' }
  | { readonly kind: 'cancelled' }
  | { readonly kind: 'failed'; readonly reason: string };

const saveOutcomeOf = (ack: Ack): SaveOutcome =>
  ack.ok
    ? { kind: 'saved' }
    : { kind: 'failed', reason: ack.error ?? 'The engine did not save the show.' };

/** Asks for a path when the show has none. */
export function saveShowWithDialog(): Promise<SaveOutcome> {
  if (!engineState()?.session.path) return saveShowAsWithDialog();
  return new Promise((resolve) => {
    commands.saveShow((ack) => resolve(saveOutcomeOf(ack)));
  });
}

export async function saveShowAsWithDialog(): Promise<SaveOutcome> {
  const api = window.lumetonDesktop;
  // In a browser these actions are disabled (`desktopOnly`).
  if (!api) return { kind: 'cancelled' };
  const suggested = engineState()?.session.path || 'Untitled';
  try {
    const path = await api.pickSaveFile('show', suggested);
    if (path == null) return { kind: 'cancelled' };
    return await new Promise((resolve) => {
      commands.saveShowAs(path, (ack) => resolve(saveOutcomeOf(ack)));
    });
  } catch (err) {
    reportFileAction('Could not save show', err);
    return { kind: 'failed', reason: shellReason(err) };
  }
}

type ListSide = 'show' | 'library';

type FileKind = Exclude<LumetonFileKind, 'show'>;

/** A controller profile belongs to no show. */
type SideOf<K extends FileKind> = K extends 'controllerProfile' ? 'library' : ListSide;

interface FileCommands {
  importFile: (path: string) => void;
  exportToFile: (id: string, path: string) => void;
}

/** For the Log. */
const FILE_WORDS: Record<FileKind, string> = {
  effect: 'effect',
  fixtureType: 'fixture type',
  stage: 'stage',
  controllerProfile: 'controller profile',
};

/** The commands per kind of file, for the show and for the library. */
const FILE_COMMANDS: { [K in FileKind]: Record<SideOf<K>, FileCommands> } = {
  effect: {
    show: { importFile: commands.importEffectFile, exportToFile: commands.exportEffectToFile },
    library: {
      importFile: commands.importEffectFileToLibrary,
      exportToFile: commands.exportLibraryEffectToFile,
    },
  },
  fixtureType: {
    show: {
      importFile: commands.importFixtureTypeFile,
      exportToFile: commands.exportFixtureTypeToFile,
    },
    library: {
      importFile: commands.importFixtureTypeFileToLibrary,
      exportToFile: commands.exportLibraryFixtureTypeToFile,
    },
  },
  stage: {
    show: { importFile: commands.importStageFile, exportToFile: commands.exportStageToFile },
    library: {
      importFile: commands.importStageFileToLibrary,
      exportToFile: commands.exportLibraryStageToFile,
    },
  },
  controllerProfile: {
    library: {
      importFile: commands.importControllerProfileFileToLibrary,
      exportToFile: commands.exportLibraryControllerProfileToFile,
    },
  },
};

/** A folder is opened, a file is selected in its folder. */
export async function showInFolder(path: string): Promise<void> {
  const api = window.lumetonDesktop;
  // In a browser these actions are disabled (`desktopOnly`).
  if (!api) return;
  try {
    await api.showInFolder(path);
  } catch (err) {
    reportFileAction(`Could not show ${path}`, err);
  }
}

/** Imports a file into the show or the library. */
export async function importFromFile<K extends FileKind>(kind: K, to: SideOf<K>): Promise<void> {
  const word = FILE_WORDS[kind];
  const sides: Record<SideOf<K>, FileCommands> = FILE_COMMANDS[kind];
  const api = window.lumetonDesktop;
  // In a browser these actions are disabled (`desktopOnly`).
  if (!api) return;
  try {
    const path = await api.pickOpenFile(kind);
    if (path != null) sides[to].importFile(path);
  } catch (err) {
    reportFileAction(`Could not open ${word} file`, err);
  }
}

/** What no file name takes on Linux or Windows. The dialog would read a slash as the way to a folder. */
const NOT_IN_FILE_NAMES = /[/\\<>:"|?*]/g;

export async function exportToFile<K extends FileKind>(
  kind: K,
  entry: { id: string; name: string },
  from: SideOf<K>,
): Promise<void> {
  const word = FILE_WORDS[kind];
  const sides: Record<SideOf<K>, FileCommands> = FILE_COMMANDS[kind];
  const api = window.lumetonDesktop;
  // In a browser these actions are disabled (`desktopOnly`).
  if (!api) return;
  try {
    const path = await api.pickSaveFile(kind, entry.name.replace(NOT_IN_FILE_NAMES, '_'));
    if (path != null) sides[from].exportToFile(entry.id, path);
  } catch (err) {
    reportFileAction(`Could not export ${word}`, err);
  }
}
