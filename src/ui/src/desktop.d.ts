/** The API of the desktop shell (`electron/preload.cjs`). Missing in a browser. */
type LumetonFileKind = 'show' | 'effect' | 'fixtureType' | 'stage' | 'controllerProfile';

type LumetonMenuAction =
  | 'new'
  | 'open'
  | 'openDemo'
  | 'save'
  | 'saveAs'
  | 'settings'
  | 'remoteAccess'
  | 'undo'
  | 'redo'
  | 'close'
  | 'tour'
  | 'keyboardShortcuts'
  | 'about';

/** With the key as it is printed (`Ctrl+Shift+S`, on a Mac `⇧⌘S`). */
interface LumetonMenuKey {
  menu: string;
  label: string;
  key: string;
}

interface LumetonThirdPartyLibrary {
  name: string;
  version: string;
  /** An SPDX expression such as `MIT OR Apache-2.0`. */
  license: string;
  licenseTexts: string[];
}

/** Written by the build (`about.json`). */
interface LumetonAbout {
  version: string;
  /** Those of Lumeton itself. */
  licenseTexts: string[];
  /** The Rust crates of engine and host. */
  engine: LumetonThirdPartyLibrary[];
  /** The npm packages of the UI and the desktop shell. */
  ui: LumetonThirdPartyLibrary[];
  /** The projects that the fixture types of the factory library are made from. */
  library: LumetonThirdPartyLibrary[];
}

interface LumetonDesktop {
  pickProgramAudio(): Promise<string | null>;
  linkProgramAudioPath(absolutePath: string): Promise<string>;
  /** The path is absolute or relative to the assets. */
  showAudioInFolder(audioPath: string): Promise<void>;
  /** The absolute path, or null if canceled. */
  pickOpenFile(kind: LumetonFileKind): Promise<string | null>;
  /**
   * The absolute path with the ending of the kind, or null if canceled. The dialog has asked before replacing
   * a file.
   */
  pickSaveFile(kind: LumetonFileKind, suggestedName: string): Promise<string | null>;
  /** Null while untitled. Restart in the Oops window opens this file. */
  setShowPath(path: string | null): void;
  /** Closing Lumeton then asks the page first. */
  setShowUnsaved(unsaved: boolean): void;
  /** Closing a window then asks the page, which keeps it open. */
  setLocked(locked: boolean): void;
  /** Keeps the computer and its screen awake. */
  setKeepAwake(on: boolean): void;
  /** The page cannot draw any more; the shell reloads it. */
  pageFailed(reason: string): void;
  /** Closes Lumeton after the page has asked about unsaved changes. */
  quit(): void;
  /** A folder is opened, a file is selected in its folder. */
  showInFolder(path: string): Promise<void>;
  menuKeys(): Promise<LumetonMenuKey[]>;
  aboutLumeton(): Promise<LumetonAbout>;
  /** For `File › Remote Access`: the six digits while remote access is on, else null. */
  setRemoteCode(code: string | null): void;
  /**
   * The address for a browser on another device (`http://192.168.1.5:9847`), or null without a network.
   * Called at once and after every change; returns an unsubscribe function.
   */
  onRemoteAddress(handler: (address: string | null) => void): () => void;
  /**
   * What Lumeton is doing while it starts (`loading fixtures…`), or null once the engine listens. Called at
   * once and after every change; returns an unsubscribe function.
   */
  onStartLine(handler: (line: string | null) => void): () => void;
  /**
   * The load of the whole computer, 0 to 1, about once a second. Returns an unsubscribe function, which also
   * ends the measuring.
   */
  onCpuLoad(handler: (load: number) => void): () => void;
  openWindow(workspace: import('./state/uiLayout').Workspace): void;
  /** Opens the `Remote Access` menu at this point of the window. */
  popupRemoteAccessMenu(x: number, y: number): void;
  /** Returns an unsubscribe function. */
  onMenuAction(handler: (action: LumetonMenuAction) => void): () => void;
  /** The absolute path of a file the user double-clicked. Returns an unsubscribe function. */
  onOpenedFile(handler: (path: string) => void): () => void;
  pathForFile(file: File): string;
}

interface Window {
  lumetonDesktop?: LumetonDesktop;
}
