'use strict';

// The desktop shell: starts the engine host and loads the built UI. The UI talks to the host over its
// WebSocket.

const {
  app,
  BrowserWindow,
  Menu,
  session,
  ipcMain,
  dialog,
  shell,
  clipboard,
  net,
  powerSaveBlocker,
  screen,
} = require('electron');
const path = require('node:path');
const fs = require('node:fs');
const os = require('node:os');
const { spawn } = require('node:child_process');
const readline = require('node:readline');
const { fileURLToPath } = require('node:url');
const { ISSUES, newIssue } = require('./problem-report.cjs');
const { RELEASE_PAGE, newerRelease } = require('./update-check.cjs');

const IS_MAC = process.platform === 'darwin';
const RENDERER_URL_FLAG = '--renderer-url=';
/** The query parameter with the workspace of a new window, read by `state/uiLayout.ts`. */
const WORKSPACE_PARAMETER = 'workspace';
/** The show file the host opens at start. Restart in the Oops window passes it on. */
const OPEN_SHOW_FLAG = '--open=';
/** For the WebSocket, and for the UI in a browser on another device. */
const HOST_PORT = 9847;
/** The UI's content security policy names the same address. */
const HOST_WS_URL = `ws://127.0.0.1:${HOST_PORT}`;
/** The host takes the pages of the app by this origin (`DESKTOP_ORIGIN` in `request.rs`). */
const DESKTOP_ORIGIN = 'lumeton://desktop';
/** How often to check whether the networks of the computer changed. */
const NETWORK_LOOK_MS = 2000;
/** `--ui-panel-deep` in tokens.css: the window color before the UI paints. */
const PANEL_DEEP = '#111214';
/** True while the host is stopped on purpose, so no Oops window opens. */
let hostStopExpected = false;
let oopsWindow = null;
/** `PREFS_UNREADABLE` in the host. */
const HOST_EXIT_PREFS_UNREADABLE = 3;
/** Why the host could not read the settings. If set, the Oops window offers to reset them. */
let unreadableSettings = null;
/** The last crash report, shown in the Oops window. */
let lastCrashPath = null;
/** Why the Oops window opened. */
let crashReason = null;
const SHOW_ENDING = '.lum';
/**
 * The files a double click may open. A show opens, a stage comes into the show, the others go into the user
 * library. `electron-builder.yml` registers the same endings.
 */
const OPENED_ENDINGS = new Set([SHOW_ENDING, '.lumctrl', '.lumfx', '.lumstage', '.lumtype']);
/** The file of the double click that started the app, or null. */
const startFile = openedFileArgument(process.argv, process.cwd());
/** Files to hand to the UI, kept until it listens. */
const openedFiles = startFile && !isShowFile(startFile) ? [startFile] : [];
const pagesTakingOpenedFiles = new Set();
/** The editor windows, the last used one at the end. */
const editorWindows = [];
/** The built UI, or the Vite URL in development. */
let uiLoadTarget = null;
/** What the pages show until the engine listens, then null. */
let startLine = 'starting engine…';
/** The six digits while remote access is on, else null. As the UI last reported it. */
let remoteCode = null;
/** As of the last look. */
let networks = currentNetworks();

/**
 * The IPv4 addresses of this computer by the system's name for the network (`wlp2s0`, `WLAN`). The host does
 * not listen on IPv6.
 */
function currentNetworks() {
  const found = [];
  for (const [name, entries] of Object.entries(os.networkInterfaces())) {
    for (const entry of entries ?? []) {
      if (entry.family === 'IPv4' && !entry.internal) found.push({ name, address: entry.address });
    }
  }
  return found;
}

function remoteUrl({ address }) {
  return `http://${address}:${HOST_PORT}`;
}

/** For the tooltip of the `remote` chip. Null without a network. */
function remoteAddress() {
  return networks[0] ? remoteUrl(networks[0]) : null;
}

/**
 * `File › Remote Access` and the menu of the `remote` chip: a checkbox, the code, and the address of each
 * network. A click copies.
 */
function remoteAccessMenu() {
  return [
    {
      label: 'Allow Remote Access',
      type: 'checkbox',
      checked: remoteCode !== null,
      click: () => {
        sendMenuAction('remoteAccess');
        // The checkbox shows the state of the engine, not the click, so it changes once the engine confirms.
        installApplicationMenu();
      },
    },
    { type: 'separator' },
    ...(remoteCode === null
      ? []
      : [
          {
            label: `Code ${remoteCode.slice(0, 3)} ${remoteCode.slice(3)}`,
            click: () => clipboard.writeText(remoteCode),
          },
        ]),
    ...(networks.length > 0
      ? networks.map((network) => ({
          label: `Copy ${remoteUrl(network)} (${network.name})`,
          click: () => clipboard.writeText(remoteUrl(network)),
        }))
      : [{ label: 'No network', enabled: false }]),
  ];
}

function followNetworks() {
  setInterval(() => {
    const now = currentNetworks();
    if (JSON.stringify(now) === JSON.stringify(networks)) return;
    networks = now;
    installApplicationMenu();
    for (const win of editorWindows) win.webContents.send('lumeton:remoteAddress', remoteAddress());
  }, NETWORK_LOOK_MS);
}

/** As the pages report it. Closing then asks first. */
let showUnsaved = false;
/** As the pages report it. The lock keeps every window open. */
let locked = false;
/** Set when closing goes on without asking. */
let quitAnswered = false;
/** The id of the power save blocker, or null. */
let awakeBlocker = null;
/** As the UI last reported it, null while untitled. */
let showPath = openShowArgument() ?? (startFile && isShowFile(startFile) ? startFile : null);

/** The show file from the command line, or null. */
function openShowArgument() {
  const arg = process.argv.find((a) => a.startsWith(OPEN_SHOW_FLAG));
  return arg ? arg.slice(OPEN_SHOW_FLAG.length) : null;
}

function isShowFile(file) {
  return path.extname(file).toLowerCase() === SHOW_ENDING;
}

/**
 * The file from a double click: the system passes its path as an argument. All other arguments are switches.
 */
function openedFileArgument(argv, workingDirectory) {
  const named = argv.slice(1).find(namesOpenedFile);
  if (!named) return null;
  // File managers on Linux pass a URL, because the desktop file says `%U`.
  return named.startsWith('file:') ? fileURLToPath(named) : path.resolve(workingDirectory, named);
}

function namesOpenedFile(argument) {
  return !argument.startsWith('-') && OPENED_ENDINGS.has(path.extname(argument).toLowerCase());
}

/** Now, or as soon as the UI listens. */
function openFileInUi(file) {
  openedFiles.push(file);
  sendOpenedFiles();
}

/** Goes to the last used window that listens. */
function sendOpenedFiles() {
  const taker = editorWindows.findLast((win) => pagesTakingOpenedFiles.has(win.webContents));
  if (!taker) return;
  for (const file of openedFiles.splice(0)) {
    taker.webContents.send('lumeton:openedFile', file);
  }
}

/** Undefined while there is none. */
function lastUsedEditorWindow() {
  return editorWindows.at(-1);
}

function isEditorPage(webContents) {
  return editorWindows.some((win) => win.webContents === webContents);
}

const AUDIO_EXTENSIONS = new Set(['.wav', '.mp3']);

/** Where the user last linked the audio of a program, null until then. */
let lastAudioFolder = null;

/** The music folder of the user, or null if the system names none. */
function musicFolder() {
  try {
    return app.getPath('music');
  } catch {
    return null;
  }
}

/**
 * Where the dialog opens: in the folder used last, else in the music folder. Either may be missing, the first
 * after a stick is unplugged. Without both, Electron opens Downloads.
 */
function programAudioFolder() {
  return [lastAudioFolder, musicFolder()].find((folder) => folder && fs.existsSync(folder));
}

/** Checks that it is a WAV or MP3 file and returns its absolute path. The file is only linked, not copied. */
function linkProgramAudioAbsolute(absolutePath) {
  const abs = path.resolve(absolutePath);
  if (!fs.existsSync(abs) || !fs.statSync(abs).isFile()) {
    throw new Error('Audio file not found');
  }
  const ext = path.extname(abs).toLowerCase();
  if (!AUDIO_EXTENSIONS.has(ext)) {
    throw new Error('Audio must be WAV or MP3');
  }
  return abs;
}

function registerDesktopIpc() {
  ipcMain.handle('lumeton:pickProgramAudio', async (event) => {
    const win = BrowserWindow.fromWebContents(event.sender);
    const result = await dialog.showOpenDialog(win ?? undefined, {
      title: 'Link audio',
      defaultPath: programAudioFolder(),
      properties: ['openFile'],
      filters: [
        { name: 'Audio', extensions: ['wav', 'mp3'] },
        { name: 'All files', extensions: ['*'] },
      ],
    });
    if (result.canceled || !result.filePaths[0]) {
      return null;
    }
    if (!STAND_IN.test(result.filePaths[0])) lastAudioFolder = path.dirname(result.filePaths[0]);
    return linkProgramAudioAbsolute(result.filePaths[0]);
  });

  ipcMain.handle('lumeton:linkProgramAudio', async (_event, absolutePath) => {
    if (typeof absolutePath !== 'string' || !absolutePath) {
      throw new Error('Missing audio path');
    }
    return linkProgramAudioAbsolute(absolutePath);
  });

  ipcMain.handle('lumeton:showAudioInFolder', async (_event, audioPath) => {
    if (typeof audioPath !== 'string' || !audioPath) {
      throw new Error('Missing audio path');
    }
    // Relative audio paths name files in the bundled assets, as in the host.
    const abs = path.isAbsolute(audioPath)
      ? path.resolve(audioPath)
      : path.resolve(path.join(resolveBundledAssets(), audioPath));
    if (!fs.existsSync(abs)) {
      throw new Error('Audio file not found');
    }
    shell.showItemInFolder(abs);
  });

  ipcMain.handle('lumeton:pickOpenFile', (event, kind) => pickOpenFile(event, filesOf(kind)));
  ipcMain.handle('lumeton:pickSaveFile', (event, kind, suggestedName) =>
    pickSaveFile(event, filesOf(kind), suggestedName),
  );

  // A folder is opened, a file is selected in its folder.
  ipcMain.handle('lumeton:showInFolder', async (_event, target) => {
    if (typeof target !== 'string' || !path.isAbsolute(target)) {
      throw new Error('Missing absolute path');
    }
    if (!fs.existsSync(target)) {
      throw new Error(`${target} not found`);
    }
    if (fs.statSync(target).isDirectory()) {
      const failed = await shell.openPath(target);
      if (failed) throw new Error(failed);
      return;
    }
    shell.showItemInFolder(target);
  });

  ipcMain.handle('lumeton:menuKeys', () => menuKeys());

  ipcMain.handle('lumeton:aboutLumeton', () => readAbout());
}

/** Written by the build: the version and the licenses of the third-party libraries. */
const ABOUT_FILE = 'about.json';

function readAbout() {
  return JSON.parse(fs.readFileSync(path.join(resolveUiRoot(), ABOUT_FILE), 'utf8'));
}

/** The signs of a Mac, in the order in which it prints them. */
const MAC_MODIFIERS = [
  ['⌃', ['Ctrl', 'Control']],
  ['⌥', ['Alt', 'Option']],
  ['⇧', ['Shift']],
  ['⌘', ['CommandOrControl', 'CmdOrCtrl', 'Command', 'Cmd']],
];

/** As the UI prints its own keys (`lib/commandKey.ts`). */
function printedKey(accelerator) {
  if (!IS_MAC) return accelerator.replace(/^(CommandOrControl|CmdOrCtrl)\+/, 'Ctrl+');
  const held = accelerator.split('+');
  const key = held.pop();
  const signs = MAC_MODIFIERS.filter(([, names]) => names.some((name) => held.includes(name)));
  return signs.map(([sign]) => sign).join('') + key;
}

/** The entries of the application menu with a shortcut, for the list of Keyboard Shortcuts. */
function menuKeys() {
  const menu = Menu.getApplicationMenu();
  if (!menu) return [];
  return menu.items.flatMap((top) =>
    (top.submenu?.items ?? []).flatMap((item) => {
      const accelerator = item.accelerator ?? item.getDefaultRoleAccelerator?.();
      if (!accelerator || !item.visible) return [];
      return [{ menu: top.label, label: item.label, key: printedKey(String(accelerator)) }];
    }),
  );
}

/**
 * What the file dialogs open and save, by kind: the endings and the words. A fixture type can also be opened
 * from a fixture file of another program.
 */
const FILES = {
  show: {
    extension: 'lum',
    opens: ['lum'],
    openTitle: 'Open show',
    saveTitle: 'Save show as',
    filter: 'Lumeton show',
  },
  effect: {
    extension: 'lumfx',
    opens: ['lumfx'],
    openTitle: 'Import effect',
    saveTitle: 'Export effect to file',
    filter: 'Lumeton effect',
  },
  fixtureType: {
    extension: 'lumtype',
    opens: ['lumtype', 'gdtf', 'qxf', 'json', 'lightkeyfxt'],
    openTitle: 'Import fixture type',
    saveTitle: 'Export fixture type to file',
    filter: 'Lumeton fixture type',
    opensFilter: 'Fixture type of Lumeton, GDTF, QLC+, OFL or Lightkey',
  },
  stage: {
    extension: 'lumstage',
    opens: ['lumstage'],
    openTitle: 'Import stage',
    saveTitle: 'Export stage to file',
    filter: 'Lumeton stage',
  },
  controllerProfile: {
    extension: 'lumctrl',
    opens: ['lumctrl'],
    openTitle: 'Import controller profile',
    saveTitle: 'Export controller profile to file',
    filter: 'Lumeton controller profile',
  },
};

function filesOf(kind) {
  if (typeof kind !== 'string' || !Object.hasOwn(FILES, kind)) {
    throw new Error(`Unknown file kind ${String(kind)}`);
  }
  return FILES[kind];
}

/** Where the user last imported or exported a file, null until then. */
let lastFileFolder = null;

/** Where the dialog opens. */
function dialogFolder(files) {
  if (files === FILES.show) {
    const shows = path.join(lumetonFolder(), 'Shows');
    fs.mkdirSync(shows, { recursive: true });
    return shows;
  }
  // The last folder may be on a stick that is unplugged by now.
  return lastFileFolder !== null && fs.existsSync(lastFileFolder)
    ? lastFileFolder
    : app.getPath('documents');
}

function rememberFolder(files, picked) {
  // The folder of a stand-in holds only that one file.
  if (files !== FILES.show && !STAND_IN.test(picked)) lastFileFolder = path.dirname(picked);
}

const ALL_FILES = { name: 'All files', extensions: ['*'] };
const saveFilters = ({ filter, extension }) => [
  { name: filter, extensions: [extension] },
  ALL_FILES,
];
const openFilters = ({ filter, opensFilter, opens }) => [
  { name: opensFilter ?? filter, extensions: opens },
  ALL_FILES,
];

async function pickOpenFile(event, files) {
  const win = BrowserWindow.fromWebContents(event.sender);
  const result = await dialog.showOpenDialog(win ?? undefined, {
    title: files.openTitle,
    defaultPath: dialogFolder(files),
    properties: ['openFile'],
    filters: openFilters(files),
  });
  if (result.canceled || !result.filePaths[0]) return null;
  rememberFolder(files, result.filePaths[0]);
  return result.filePaths[0];
}

/**
 * Whether the save dialog asks before it replaces a file. On Windows, on a Mac and in the Flatpak it always
 * does. On the rest of Linux it depends on which dialog Electron shows, and Electron does not tell, so
 * Lumeton asks itself.
 */
const SAVE_DIALOG_ASKS = process.platform === 'win32' || IS_MAC || Boolean(process.env.FLATPAK_ID);

/**
 * What the dialog returns in the Flatpak for a file it may not reach itself. It stands for that one name
 * only: writing any other name there gives no error, but the file never appears in the chosen folder.
 */
const STAND_IN = /^\/run\/(user\/\d+|flatpak)\/doc\//;

/** The path with the right ending, or null if canceled. Asks before an existing file is replaced. */
async function pickSaveFile(event, files, suggestedName) {
  const win = BrowserWindow.fromWebContents(event.sender);
  const ending = `.${files.extension}`;
  const hasEnding = (name) => name.toLowerCase().endsWith(ending);
  const withEnding = (name) => (hasEnding(name) ? name : `${name}${ending}`);
  // Where Lumeton asks, the name goes in without its ending, so the portal dialog finds no such file and
  // does not ask as well.
  const shown = (name) =>
    !SAVE_DIALOG_ASKS && hasEnding(name) ? name.slice(0, -ending.length) : name;
  const named =
    typeof suggestedName === 'string' && suggestedName.trim()
      ? path.basename(suggestedName.trim())
      : 'Untitled';
  let suggested = path.join(dialogFolder(files), withEnding(named));
  let title = files.saveTitle;
  for (;;) {
    const result = await dialog.showSaveDialog(win ?? undefined, {
      title,
      defaultPath: shown(suggested),
      filters: saveFilters(files),
    });
    if (result.canceled || !result.filePath) return null;
    rememberFolder(files, result.filePath);
    // With the ending added it may be the name of another file, which the dialog did not ask about.
    const file = withEnding(result.filePath);
    if (file !== result.filePath && STAND_IN.test(file)) {
      suggested = path.join(dialogFolder(files), path.basename(file));
      title = `${files.saveTitle} (the name needs the ending ${ending})`;
      continue;
    }
    const asked = SAVE_DIALOG_ASKS && file === result.filePath;
    if (asked || !fs.existsSync(file) || (await agreesToReplace(win, file))) return file;
    suggested = file;
  }
}

async function agreesToReplace(win, file) {
  const { response } = await dialog.showMessageBox(win ?? undefined, {
    type: 'warning',
    title: 'Lumeton',
    message: `${path.basename(file)} already exists. Do you want to replace it?`,
    detail: `Replacing it overwrites the file in ${path.dirname(file)}.`,
    buttons: ['Cancel', 'Replace'],
    defaultId: 0,
    cancelId: 0,
    noLink: true,
  });
  return response === 1;
}

/** Development only: `--renderer-url=…` loads the UI from Vite and starts no host. */
function viteDevUrl() {
  if (app.isPackaged) return null;
  const arg = process.argv.find((a) => a.startsWith(RENDERER_URL_FLAG));
  if (!arg) return null;
  const url = new URL(arg.slice(RENDERER_URL_FLAG.length));
  const local = url.hostname === '127.0.0.1' || url.hostname === 'localhost';
  if (url.protocol !== 'http:' || !local) {
    throw new Error(`Refusing non-local renderer URL: ${url.href}`);
  }
  return url.href;
}

/** Packaged: in the app's resources. Otherwise: what `cargo build` writes. */
function resolveHostBinary() {
  const name = process.platform === 'win32' ? 'lumeton.exe' : 'lumeton';
  if (app.isPackaged) {
    return path.join(process.resourcesPath, name);
  }
  return path.join(__dirname, '..', '..', 'target', 'debug', name);
}

function resolveUiRoot() {
  if (app.isPackaged) {
    return path.join(process.resourcesPath, 'ui');
  }
  return path.join(__dirname, '..', 'dist');
}

/** The library, the demo show and its audio. */
function resolveBundledAssets() {
  if (app.isPackaged) {
    return path.join(process.resourcesPath, 'assets');
  }
  return path.join(__dirname, '..', '..', '..', 'assets');
}

/** Linux: ~/.local/share/lumeton/logs, Windows: %LOCALAPPDATA%\lumeton\logs, Mac: ~/Library/Logs/Lumeton */
function logsDir() {
  if (IS_MAC) return path.join(os.homedir(), 'Library', 'Logs', 'Lumeton');
  if (process.platform === 'win32') {
    const base = process.env.LOCALAPPDATA || path.join(os.homedir(), 'AppData', 'Local');
    return path.join(base, 'lumeton', 'logs');
  }
  const xdg = process.env.XDG_DATA_HOME || path.join(os.homedir(), '.local', 'share');
  return path.join(xdg, 'lumeton', 'logs');
}

/**
 * For the host's prefs.json. Linux: ~/.config/lumeton, Windows: %APPDATA%\Lumeton, Mac:
 * ~/Library/Application Support/Lumeton
 */
function configFolder() {
  return path.join(app.getPath('appData'), process.platform === 'linux' ? 'lumeton' : 'Lumeton');
}

/**
 * The user's shows and library: `Lumeton` in the Documents folder of the system, whatever that is called
 * (`~/Dokumente` on a German Linux).
 */
function lumetonFolder() {
  return path.join(app.getPath('documents'), 'Lumeton');
}

/**
 * The first access makes macOS ask the user whether Lumeton may use Documents, and it waits for the answer.
 * Asked before the host starts, because that one has to be up within seconds. After a No the host tells the
 * user where to allow it.
 */
async function askForDocuments() {
  try {
    await fs.promises.mkdir(lumetonFolder(), { recursive: true });
    await fs.promises.readdir(lumetonFolder());
  } catch (err) {
    console.error(err);
  }
}

/** @type {import('node:child_process').ChildProcess | null} */
let hostProcess = null;

/** For finding faults, since the app started: what the host writes to stderr, the times of the start, dead pages. */
function hostLogPath() {
  return path.join(logsDir(), 'host.log');
}

/**
 * Never throws, for example on a full disk: the light still runs, and an uncaught error would open the Oops
 * window.
 */
function appendToHostLog(text) {
  try {
    fs.appendFileSync(hostLogPath(), text);
  } catch (err) {
    console.error(err);
  }
}

/** Empty before the first line. */
function hostLogLines() {
  if (!fs.existsSync(hostLogPath())) return [];
  return fs.readFileSync(hostLogPath(), 'utf8').split(/\r?\n/).filter(Boolean);
}

/** The last line without its time and area, which is the reason the host gave before it exited. */
function lastReason(hostErrors) {
  return hostErrors
    .trimEnd()
    .split('\n')
    .at(-1)
    .replace(/^\d\d:\d\d:\d\d\.\d{3} [a-z-]+: /, '');
}

/** For a report. An unreadable log must not keep the user from reporting. */
function endOfHostLog() {
  try {
    const lines = hostLogLines().slice(-80);
    return lines.length > 0 ? lines : ['host.log is empty'];
  } catch (err) {
    return [`host.log could not be read: ${err.message}`];
  }
}

/** Why the app stopped, and the end of the host log. Stays on this computer. */
function writeCrashReport(reason) {
  fs.mkdirSync(logsDir(), { recursive: true });
  const crashPath = path.join(logsDir(), 'last-crash.txt');
  const lines = [
    `reason: ${reason || 'unknown'}`,
    `time: ${new Date().toISOString()}`,
    `user data: ${path.dirname(logsDir())}`,
    '--- end of host.log ---',
  ];
  lines.push(...endOfHostLog());
  fs.writeFileSync(crashPath, `${lines.join('\n')}\n`);
  return crashPath;
}

/** With the commit, as in `Help › About Lumeton`; without the built UI only the version is known. */
function lumetonVersion() {
  try {
    return readAbout().version;
  } catch {
    return app.getVersion();
  }
}

function packageKind() {
  if (!app.isPackaged) return 'development';
  if (process.env.APPIMAGE) return 'AppImage';
  if (process.env.FLATPAK_ID) return 'Flatpak';
  if (IS_MAC) return 'dmg';
  if (process.platform !== 'win32') return 'unpacked';
  // The installer puts its uninstaller beside the program.
  const { dir, base } = path.parse(process.execPath);
  return fs.existsSync(path.join(dir, `Uninstall ${base}`)) ? 'installed' : 'ZIP';
}

function systemName() {
  if (process.platform === 'win32') return `${os.version()} ${os.release()}`;
  if (IS_MAC) return `macOS ${process.getSystemVersion()}, ${process.arch}`;
  const kernel = `${os.type()} ${os.release()}`;
  // Inside a Flatpak, `/etc` belongs to its runtime.
  for (const file of ['/run/host/os-release', '/etc/os-release']) {
    try {
      const name = /^PRETTY_NAME="?(.*?)"?$/m.exec(fs.readFileSync(file, 'utf8'))?.[1];
      if (name) return `${name}, ${kernel}`;
    } catch {
      // Not every system has both files.
    }
  }
  return kernel;
}

function processorAndMemory() {
  const cores = os.cpus();
  const gigabytes = (os.totalmem() / 1024 ** 3).toFixed(1);
  return `${cores[0]?.model.trim() ?? 'Unknown processor'}, ${cores.length} threads, ${gigabytes} GB memory`;
}

/** By the vendor id of PCI. */
const GRAPHICS_VENDORS = new Map([
  [0x8086, 'Intel'],
  [0x10de, 'NVIDIA'],
  [0x1002, 'AMD'],
]);

/**
 * The cards with their PCI ids, because Electron knows no names, and whether the stage is drawn by one of them.
 * Without a working card Electron refuses, and that is worth a line too.
 */
async function graphicsCards() {
  try {
    const { gpuDevice } = await app.getGPUInfo('basic');
    const cards = gpuDevice.map(({ vendorId, deviceId, driverVersion, active }) => {
      const ids = [vendorId, deviceId].map((id) => id.toString(16).padStart(4, '0')).join(':');
      const card = [GRAPHICS_VENDORS.get(vendorId), ids, driverVersion].filter(Boolean).join(' ');
      return active && gpuDevice.length > 1 ? `${card} (in use)` : card;
    });
    return `Graphics ${cards.join(', ')}, WebGL ${app.getGPUFeatureStatus().webgl}`;
  } catch (err) {
    return `Graphics unknown: ${err.message}`;
  }
}

/** In real pixels. */
function screens() {
  const each = screen.getAllDisplays().map(({ size, scaleFactor }) => {
    const [width, height] = [size.width, size.height].map((side) => Math.round(side * scaleFactor));
    return `${width}x${height} at ${Math.round(scaleFactor * 100)} %`;
  });
  return `Screen ${each.join(', ')}`;
}

/** What a fault may depend on. Nothing here tells who the user is. */
async function systemFacts() {
  return [
    `Lumeton ${lumetonVersion()}, ${packageKind()}`,
    systemName(),
    processorAndMemory(),
    await graphicsCards(),
    screens(),
  ].join('\n');
}

const REPORT_OPENED = `Submit the issue in the browser. The whole report is in the clipboard; if no browser opened, paste it into a new issue at ${ISSUES}.`;
const REPORT_BY_HAND = `The whole report is in the clipboard: paste it into a new issue at ${ISSUES}.`;

/**
 * Puts the report into the clipboard and opens it in the browser as a new issue on GitHub. False if no browser
 * opened; on Linux a browser that fails later goes unnoticed.
 * @param {string | null} reason null without a crash
 */
async function reportProblem(reason) {
  const { link, report } = newIssue(
    {
      reason,
      system: await systemFacts(),
      log: endOfHostLog(),
    },
    { home: os.homedir(), app: process.resourcesPath },
  );
  await clipboard.writeText(report);
  try {
    await shell.openExternal(link);
    return true;
  } catch (err) {
    console.error(err);
    return false;
  }
}

/** `Help › Report a Problem`, for a fault without a crash. Works without the page, which may be the fault. */
async function reportFromMenu() {
  if (!(await reportProblem(null))) await showNoBrowserOpened(REPORT_BY_HAND);
}

function showNoBrowserOpened(detail) {
  return dialog.showMessageBox({
    type: 'warning',
    title: 'Lumeton',
    message: 'No browser opened',
    detail,
    buttons: ['OK'],
    noLink: true,
  });
}

const QUICKSTART = 'github.com/bjoernebner/lumeton/blob/main/QUICKSTART.md';

/** `Help › Quickstart`. */
async function openQuickstart() {
  try {
    await shell.openExternal(`https://${QUICKSTART}`);
  } catch (err) {
    console.error(err);
    await showNoBrowserOpened(`The quickstart is at ${QUICKSTART}.`);
  }
}

let lookingForUpdates = false;

/** `Help › Check for Updates…`. The user downloads and installs a new version themselves. */
async function checkForUpdates() {
  // A second click while GitHub is still to answer.
  if (lookingForUpdates) return;
  lookingForUpdates = true;
  try {
    const current = app.getVersion();
    const newer = await newerRelease(net.fetch, current);
    if (newer === null) {
      await showUpdateAnswer('Lumeton is up to date', `You have ${current}, the newest version.`);
    } else if (
      await showUpdateAnswer(
        `Lumeton ${newer} is out`,
        `You have ${current}. What is new and the downloads are at ${RELEASE_PAGE}.`,
        'Open in Browser',
      )
    ) {
      await shell.openExternal(`https://${RELEASE_PAGE}`);
    }
  } catch (err) {
    console.error(err);
    await showUpdateAnswer(
      'Lumeton could not look for updates',
      `Check your internet connection, or look at ${RELEASE_PAGE} yourself.`,
    );
  } finally {
    lookingForUpdates = false;
  }
}

/** True if the user pressed `action`. Without one there is only `OK`. */
async function showUpdateAnswer(message, detail, action) {
  const { response } = await dialog.showMessageBox({
    type: 'info',
    title: 'Lumeton',
    message,
    detail,
    buttons: action ? [action, 'Close'] : ['OK'],
    defaultId: 0,
    cancelId: action ? 1 : 0,
    noLink: true,
  });
  return action !== undefined && response === 0;
}

/**
 * Opens the Oops window, which points to the crash report.
 * @param {string} reason
 */
function showOops(reason) {
  if (oopsWindow) return;
  crashReason = reason;
  // The Oops window must appear even if the log folder is not writable.
  try {
    lastCrashPath = writeCrashReport(reason);
  } catch (err) {
    console.error(err);
  }

  const preload = path.join(__dirname, 'oops-preload.cjs');
  const win = new BrowserWindow({
    width: 520,
    height: 360,
    resizable: false,
    minimizable: false,
    maximizable: false,
    title: 'Lumeton',
    backgroundColor: PANEL_DEEP,
    icon: path.join(__dirname, '..', 'build-icons', 'icon.png'),
    webPreferences: {
      preload,
      contextIsolation: true,
      nodeIntegration: false,
      sandbox: true,
    },
  });
  oopsWindow = win;
  win.setMenuBarVisibility(false);
  // Without a host this window is the only way on, so closing it quits. While the host runs, the editor still
  // works.
  win.on('closed', () => {
    oopsWindow = null;
    if (!hostProcess) quitWithoutAsking();
  });
  void win.loadFile(path.join(__dirname, 'oops.html'));
}

/** How long the host may take to close its DMX outputs before it is killed. */
const HOST_STOP_MS = 2000;
/** A promise while the host is being stopped, else null. */
let hostStopping = null;

/**
 * Closes the host's stdin, so it ends its DMX outputs and the fixtures see no signal instead of the last
 * frame. Kills it if it takes too long. Resolves when the host is gone.
 */
function stopHost() {
  hostStopExpected = true;
  if (hostStopping) return hostStopping;
  const child = hostProcess;
  hostProcess = null;
  if (!child || child.exitCode != null || child.signalCode != null) return Promise.resolve();
  hostStopping = new Promise((resolve) => {
    const kill = setTimeout(() => child.kill('SIGKILL'), HOST_STOP_MS);
    child.once('exit', () => {
      clearTimeout(kill);
      hostStopping = null;
      resolve();
    });
    child.stdin.end();
  });
  return hostStopping;
}

/** How long the host may take until it listens. Long, because a slow computer must not lose its start. */
const HOST_START_MS = 60_000;
/** Another program on the port may take the connection and never answer. */
const HOST_ANSWER_MS = 2000;

/** A full WebSocket handshake, because a bare TCP probe would show up in host.log as an error. */
function hostAnswers() {
  return new Promise((resolve) => {
    setTimeout(() => resolve(false), HOST_ANSWER_MS);
    const socket = new WebSocket(HOST_WS_URL);
    socket.onopen = () => {
      socket.close();
      resolve(true);
    };
    socket.onerror = () => resolve(false);
  });
}

/** The page of the built UI. */
function resolveUiIndex() {
  const index = path.join(resolveUiRoot(), 'index.html');
  if (fs.existsSync(index)) return index;
  const hint = app.isPackaged ? '' : '\nBuild it with: npm run build';
  throw new Error(`UI build missing: ${index}${hint}`);
}

/**
 * Starts the host and resolves once it listens.
 * @returns {Promise<void>}
 */
function spawnHost() {
  const bin = resolveHostBinary();
  if (!fs.existsSync(bin)) {
    const hint = app.isPackaged ? '' : '\nBuild it with: cargo build -p lumeton-host';
    return Promise.reject(new Error(`Host binary not found: ${bin}${hint}`));
  }

  fs.mkdirSync(logsDir(), { recursive: true });
  fs.writeFileSync(hostLogPath(), '');
  logStart('Electron ready');

  return new Promise((resolve, reject) => {
    const args = [
      '--assets',
      resolveBundledAssets(),
      '--ui',
      resolveUiRoot(),
      '--config',
      configFolder(),
      '--user-library',
      path.join(lumetonFolder(), 'Library'),
      '--sources',
      path.join(lumetonFolder(), 'Sources'),
    ];
    if (showPath) args.push('--open', showPath);
    const child = spawn(bin, args, {
      // stdin stays open, so the host exits when the shell goes away. stdout carries the steps of the
      // start, stderr the errors.
      stdio: ['pipe', 'pipe', 'pipe'],
    });
    hostProcess = child;

    let settled = false;

    const fail = (err) => {
      // Stopped on purpose here means that the user closed the window during the start.
      if (settled || hostStopExpected) return;
      settled = true;
      clearTimeout(tooLong);
      void stopHost();
      reject(err);
    };
    const tooLong = setTimeout(
      () => fail(new Error(`Host did not listen within ${HOST_START_MS / 1000} s`)),
      HOST_START_MS,
    );

    readline.createInterface({ input: child.stdout }).on('line', (step) => {
      if (settled || !Object.hasOwn(START_STEPS, step)) return;
      showStartLine(START_STEPS[step]());
      if (step !== 'listening') return;
      settled = true;
      clearTimeout(tooLong);
      resolve();
    });

    // Synchronous, so the file is complete when the crash report reads it.
    child.stderr.setEncoding('utf8');
    let errorsAtStart = '';
    child.stderr.on('data', (chunk) => {
      if (!settled) errorsAtStart += chunk;
      appendToHostLog(chunk);
      process.stderr.write(chunk);
    });

    child.on('error', (err) => fail(err));
    // `close` comes after stderr is drained, so the last lines of the host are in the log.
    child.on('close', (code, signal) => {
      clearTimeout(tooLong);
      if (!settled && !hostStopExpected) {
        if (code === HOST_EXIT_PREFS_UNREADABLE) unreadableSettings = lastReason(errorsAtStart);
        fail(new Error(`Host exited before ready (code=${code}, signal=${signal})`));
        return;
      }
      hostProcess = null;
      // What the pages reported went with the engine.
      showUnsaved = false;
      locked = false;
      keepAwake(false);
      if (hostStopExpected) return;
      showOops(`host exited (code=${code}, signal=${signal})`);
    });
  });
}

/** The words the host writes to stdout while it starts (`StartStep`), and what the pages show for them. */
const START_STEPS = {
  loadingFixtures: () => 'loading fixtures…',
  openingShow: () => `opening ${path.basename(showPath, SHOW_ENDING)}…`,
  listening: () => null,
};

function showStartLine(line) {
  startLine = line;
  for (const win of editorWindows) win.webContents.send('lumeton:startLine', startLine);
}

/** With the lines of the host, host.log then shows which part of a slow start takes long. */
function logStart(what) {
  const started = process.getCreationTime();
  if (started === null) return;
  logLine('start', `${what} after ${Math.round(Date.now() - started)} ms`);
}

/** Sends a menu action to the focused window. */
function sendMenuAction(action) {
  const win = BrowserWindow.getFocusedWindow();
  if (!win || win.isDestroyed()) return;
  win.webContents.send('lumeton:menuAction', action);
}

function quitWithoutAsking() {
  quitAnswered = true;
  app.quit();
}

/** How long a page may take to confirm the request to close. */
const PAGE_HEARS_MS = 3000;
/** The timer while a page has not confirmed the request to close, else null. */
let closeUnheard = null;

/**
 * Asks the page to close: with the lock on it only blinks, otherwise it asks about unsaved changes and
 * answers with `lumeton:quit`, or not at all on Cancel. If the page does not respond, the shell asks itself.
 * `closing` is this window or all of Lumeton.
 */
function askBeforeClosing(win, closing) {
  if (win.isDestroyed()) return;
  if (win.isMinimized()) win.restore();
  win.focus();
  if (win.webContents.isCrashed()) {
    void askInPlaceOfPage(win, closing);
    return;
  }
  win.webContents.send('lumeton:menuAction', 'close');
  closeUnheard ??= setTimeout(() => {
    closeUnheard = null;
    void askInPlaceOfPage(win, closing);
  }, PAGE_HEARS_MS);
}

let askingInPlaceOfPage = false;

/**
 * For a page that is gone: load it again, which brings the show back from the engine, or close without
 * saving. The lock does not count here, because nobody could open it.
 */
async function askInPlaceOfPage(win, closing) {
  if (askingInPlaceOfPage || win.isDestroyed()) return;
  askingInPlaceOfPage = true;
  const unsaved = showUnsaved
    ? 'The show has unsaved changes: reload to save them, closing Lumeton loses them.'
    : 'The show is saved.';
  const { response } = await dialog.showMessageBox(win, {
    type: 'warning',
    title: 'Lumeton',
    message: 'This window does not respond',
    detail: `The light plays on until Lumeton closes. ${unsaved}`,
    buttons: ['Reload', closing === 'window' ? 'Close Window' : 'Close Lumeton', 'Cancel'],
    defaultId: 0,
    cancelId: 2,
    noLink: true,
  });
  askingInPlaceOfPage = false;
  if (response === 0) reloadDeadPage(win);
  else if (response === 1 && closing === 'window') win.destroy();
  else if (response === 1) quitWithoutAsking();
}

/** A page that dies again within this time is not reloaded a second time. */
const PAGE_LIVES_MS = 10_000;
/** By page. */
const pagesRevivedAt = new WeakMap();

function reloadDeadPage(win) {
  if (win.isDestroyed()) return;
  const page = win.webContents;
  pagesRevivedAt.delete(page);
  // A page that hangs does not reload, so its process has to go first. Electron's own way crashes it, and the
  // system may then write its memory to disk for many seconds.
  const pid = page.getOSProcessId();
  if (page.isCrashed()) page.reload();
  // 0 means a process that is still starting, and for `kill` it would mean Lumeton itself.
  else if (pid !== 0) process.kill(pid, 'SIGKILL');
}

/** In the format of the host's own lines. */
function logLine(area, message) {
  const now = new Date();
  const time = `${now.toTimeString().slice(0, 8)}.${String(now.getMilliseconds()).padStart(3, '0')}`;
  const line = `${time} ${area}: ${message}\n`;
  process.stderr.write(line);
  appendToHostLog(line);
}

/**
 * Reloads the page after its process died or React gave up. Engine and light go on, and the page finds the
 * show as it was.
 */
function reviveDeadPage(win, reason) {
  const page = win.webContents;
  pagesTakingOpenedFiles.delete(page);
  logLine('window', `The page of a window is gone: ${reason}`);
  if (Date.now() - (pagesRevivedAt.get(page) ?? 0) < PAGE_LIVES_MS) {
    void askInPlaceOfPage(win, editorWindows.length > 1 ? 'window' : 'app');
    return;
  }
  pagesRevivedAt.set(page, Date.now());
  // Not inside the event: Chromium is still cleaning up the dead process, and a reload then crashes the whole
  // app.
  setImmediate(() => {
    if (!win.isDestroyed()) page.reload();
  });
}

/** Keeps the computer and its screen awake, or lets them sleep again. */
function keepAwake(on) {
  if (on === (awakeBlocker !== null)) return;
  if (on) {
    awakeBlocker = powerSaveBlocker.start('prevent-display-sleep');
  } else {
    powerSaveBlocker.stop(awakeBlocker);
    awakeBlocker = null;
  }
}

function installApplicationMenu() {
  /** @type {import('electron').MenuItemConstructorOptions[]} */
  const template = [
    ...(IS_MAC ? [macAppMenu()] : []),
    {
      label: 'File',
      submenu: [
        {
          label: 'New',
          accelerator: 'CmdOrCtrl+N',
          click: () => sendMenuAction('new'),
        },
        {
          label: 'Open…',
          accelerator: 'CmdOrCtrl+O',
          click: () => sendMenuAction('open'),
        },
        { label: 'Open Demo Show', click: () => sendMenuAction('openDemo') },
        { type: 'separator' },
        {
          label: 'Save',
          accelerator: 'CmdOrCtrl+S',
          click: () => sendMenuAction('save'),
        },
        {
          label: 'Save As…',
          accelerator: 'CmdOrCtrl+Shift+S',
          click: () => sendMenuAction('saveAs'),
        },
        { type: 'separator' },
        ...(IS_MAC ? [] : [settingsItem()]),
        { label: 'Remote Access', submenu: remoteAccessMenu() },
        ...(IS_MAC ? [] : [{ type: 'separator' }, { role: 'quit' }]),
      ],
    },
    {
      // The page handles these keys (useUndoShortcut), so a text field keeps its own undo. A Mac asks the menu
      // for every key the page leaves alone, so the menu needs those of the text fields.
      label: 'Edit',
      submenu: [
        {
          label: 'Undo',
          accelerator: 'CmdOrCtrl+Z',
          registerAccelerator: false,
          click: () => sendMenuAction('undo'),
        },
        {
          label: 'Redo',
          accelerator: 'CmdOrCtrl+Shift+Z',
          registerAccelerator: false,
          click: () => sendMenuAction('redo'),
        },
        ...(IS_MAC
          ? [
              { type: 'separator' },
              { role: 'cut' },
              { role: 'copy' },
              { role: 'paste' },
              { role: 'selectAll' },
            ]
          : []),
      ],
    },
    {
      label: 'View',
      submenu: [
        {
          label: 'New Window',
          accelerator: 'CmdOrCtrl+Shift+N',
          enabled: uiLoadTarget !== null,
          click: () => createEditorWindow('arrange'),
        },
        { type: 'separator' },
        { role: 'togglefullscreen' }, // F11, on a Mac Ctrl+Cmd+F
        ...(!app.isPackaged
          ? [{ type: 'separator' }, { role: 'reload' }, { role: 'toggleDevTools' }]
          : []),
      ],
    },
    ...(IS_MAC
      ? [
          {
            label: 'Window',
            role: 'window',
            submenu: [
              { role: 'minimize' },
              { role: 'zoom' },
              { type: 'separator' },
              { role: 'front' },
            ],
          },
        ]
      : []),
    {
      label: 'Help',
      submenu: [
        { label: 'Quickstart', click: () => void openQuickstart() },
        { label: 'First Light Tour', click: () => sendMenuAction('tour') },
        { label: 'Keyboard Shortcuts', click: () => sendMenuAction('keyboardShortcuts') },
        { label: 'Report a Problem', click: () => void reportFromMenu() },
        ...(IS_MAC
          ? []
          : [updatesItem(), { label: 'About Lumeton', click: () => sendMenuAction('about') }]),
      ],
    },
  ];
  Menu.setApplicationMenu(Menu.buildFromTemplate(template));
}

function updatesItem() {
  return { label: 'Check for Updates…', click: () => void checkForUpdates() };
}

/** The first menu of a Mac, which carries the name of the app. */
function macAppMenu() {
  return {
    label: 'Lumeton',
    submenu: [
      { label: 'About Lumeton', click: () => sendMenuAction('about') },
      updatesItem(),
      { type: 'separator' },
      settingsItem(),
      { type: 'separator' },
      { role: 'hide', label: 'Hide Lumeton' },
      { role: 'hideOthers' },
      { role: 'unhide' },
      { type: 'separator' },
      { role: 'quit', label: 'Quit Lumeton' },
    ],
  };
}

/** The page handles the key itself (useKeyCommands), so it also works in a browser. */
function settingsItem() {
  return {
    label: 'Settings…',
    accelerator: 'CmdOrCtrl+,',
    registerAccelerator: false,
    click: () => sendMenuAction('settings'),
  };
}

/**
 * Opens an editor window with its own connection to the host. Only the first window names no
 * `workspace`; the page offers the tour only there.
 */
function createEditorWindow(workspace) {
  if (uiLoadTarget === null) return;
  const win = new BrowserWindow({
    width: 1600,
    height: 960,
    // The smallest supported screen is 1366 x 768.
    minWidth: 1366,
    minHeight: 700,
    show: false,
    title: 'Lumeton',
    backgroundColor: PANEL_DEEP,
    icon: path.join(__dirname, '..', 'build-icons', 'icon.png'),
    webPreferences: {
      preload: path.join(__dirname, 'preload.cjs'),
      contextIsolation: true,
      nodeIntegration: false,
      sandbox: true,
      webSecurity: true,
      devTools: !app.isPackaged,
    },
  });

  win.once('ready-to-show', () => {
    win.show();
    if (workspace === null) logStart('window open');
  });
  editorWindows.push(win);
  win.on('focus', () => {
    editorWindows.splice(editorWindows.indexOf(win), 1);
    editorWindows.push(win);
  });
  // `webContents` is gone once the window is closed, so the page is kept for the cleanup.
  const page = win.webContents;
  // A page that reloads listens again once its UI is up.
  page.on('did-start-loading', () => {
    pagesTakingOpenedFiles.delete(page);
  });
  page.on('render-process-gone', (_event, { reason, exitCode }) => {
    if (reason !== 'clean-exit') reviveDeadPage(win, `${reason}, code=${exitCode}`);
  });
  // Closing the last window closes Lumeton, so unsaved changes ask first. The lock keeps every window open.
  win.on('close', (event) => {
    const isLast = editorWindows.length === 1;
    if (quitAnswered || !(locked || (showUnsaved && isLast))) return;
    event.preventDefault();
    askBeforeClosing(win, isLast ? 'app' : 'window');
  });
  win.on('closed', () => {
    pagesTakingOpenedFiles.delete(page);
    editorWindows.splice(editorWindows.indexOf(win), 1);
  });

  const query = workspace === null ? {} : { [WORKSPACE_PARAMETER]: workspace };
  if (uiLoadTarget.startsWith('http://') || uiLoadTarget.startsWith('https://')) {
    const url = new URL(uiLoadTarget);
    for (const [key, value] of Object.entries(query)) url.searchParams.set(key, value);
    void win.loadURL(url.href);
  } else {
    void win.loadFile(uiLoadTarget, { query });
  }
}

/** Opens the first window. */
function startEditor(loadTarget) {
  uiLoadTarget = loadTarget;
  installApplicationMenu();
  createEditorWindow(null);
}

// Keeps Chromium's own files out of the folder with the user's prefs. Must be set before the app is ready.
app.setPath('userData', path.join(configFolder(), 'electron'));

app.on('web-contents-created', (_event, contents) => {
  contents.setWindowOpenHandler(() => ({ action: 'deny' }));
  contents.on('will-navigate', (event) => event.preventDefault());
  contents.on('will-attach-webview', (event) => event.preventDefault());
});

ipcMain.handle('lumeton:oopsInfo', async () => ({
  crashPath: lastCrashPath || path.join(logsDir(), 'last-crash.txt'),
  logsDir: logsDir(),
  unreadableSettings,
  hasSavedShow: showPath !== null && fs.existsSync(showPath),
}));

ipcMain.handle('lumeton:oopsOpenLogs', async () => {
  const dir = logsDir();
  fs.mkdirSync(dir, { recursive: true });
  await shell.openPath(dir);
});

/** Resolves with the line the window then shows. */
ipcMain.handle('lumeton:oopsReport', async () =>
  (await reportProblem(crashReason)) ? REPORT_OPENED : `No browser opened. ${REPORT_BY_HAND}`,
);

ipcMain.handle('lumeton:oopsQuit', async () => {
  // After a crash the page may not answer, so nothing is asked.
  quitWithoutAsking();
});

ipcMain.handle('lumeton:oopsRestart', () => restartApp());

/** Deletes the settings that the host cannot read and restarts. Only the user decides this. */
ipcMain.handle('lumeton:oopsResetSettings', async () => {
  if (unreadableSettings == null) return;
  fs.rmSync(path.join(configFolder(), 'prefs.json'), { force: true });
  await restartApp();
});

/**
 * Restarts with the last saved show file. The host still runs if only this process failed. It has to stop
 * first, because the new one needs the port.
 */
async function restartApp() {
  await stopHost();
  // The file of the double click is already handled, so only the show is passed on.
  const args = process.argv
    .slice(1)
    .filter((a) => !a.startsWith(OPEN_SHOW_FLAG) && !namesOpenedFile(a));
  if (showPath) args.push(`${OPEN_SHOW_FLAG}${showPath}`);
  // An AppImage unmounts its files when this process exits, so the new app starts from the single file.
  const execPath = process.env.APPIMAGE;
  app.relaunch(execPath ? { execPath, args } : { args });
  app.exit(0);
}

ipcMain.on('lumeton:wantsStartLine', (event) => {
  event.sender.send('lumeton:startLine', startLine);
});

let editorWasUp = false;
ipcMain.on('lumeton:takesOpenedFiles', (event) => {
  if (!isEditorPage(event.sender)) return;
  if (!editorWasUp) logStart('editor open');
  editorWasUp = true;
  pagesTakingOpenedFiles.add(event.sender);
  sendOpenedFiles();
});

// The UI lost its engine, so files wait until it is back.
ipcMain.on('lumeton:leavesOpenedFiles', (event) => {
  pagesTakingOpenedFiles.delete(event.sender);
});

// Every window reports the same engine, so the last report counts.
ipcMain.on('lumeton:remoteCode', (event, code) => {
  if (!isEditorPage(event.sender) || (code !== null && typeof code !== 'string')) return;
  remoteCode = code;
  installApplicationMenu();
});

ipcMain.on('lumeton:wantsRemoteAddress', (event) => {
  event.sender.send('lumeton:remoteAddress', remoteAddress());
});

/**
 * How long all cores together have worked and could have worked, in milliseconds. The load lies between two
 * looks. The idle time does not help here: Node leaves out the time in which a core waits for the disk.
 */
ipcMain.handle('lumeton:cpuTimes', () => {
  const cores = os.cpus();
  let worked = 0;
  for (const { times } of cores) worked += times.user + times.nice + times.sys + times.irq;
  return { worked, possible: cores.length * performance.now() };
});

ipcMain.on('lumeton:popupRemoteAccessMenu', (event, x, y) => {
  const window = BrowserWindow.fromWebContents(event.sender);
  if (!window || typeof x !== 'number' || typeof y !== 'number') return;
  Menu.buildFromTemplate(remoteAccessMenu()).popup({ window, x: Math.round(x), y: Math.round(y) });
});

ipcMain.on('lumeton:openWindow', (event, workspace) => {
  if (!isEditorPage(event.sender)) return;
  if (typeof workspace !== 'string') {
    console.error(`Ignored new window from the UI, no workspace named: ${String(workspace)}`);
    return;
  }
  createEditorWindow(workspace);
});

// Every window reports the same engine, so the last report counts.
ipcMain.on('lumeton:showUnsaved', (event, unsaved) => {
  if (!isEditorPage(event.sender) || typeof unsaved !== 'boolean') return;
  showUnsaved = unsaved;
});

ipcMain.on('lumeton:pageFailed', (event, reason) => {
  const win = editorWindows.find((item) => item.webContents === event.sender);
  if (win && typeof reason === 'string') reviveDeadPage(win, reason);
});

ipcMain.on('lumeton:locked', (event, on) => {
  if (!isEditorPage(event.sender) || typeof on !== 'boolean') return;
  locked = on;
});

ipcMain.on('lumeton:keepAwake', (event, on) => {
  if (!isEditorPage(event.sender) || typeof on !== 'boolean') return;
  keepAwake(on);
});

ipcMain.on('lumeton:heardClose', () => {
  clearTimeout(closeUnheard);
  closeUnheard = null;
});

// The user chose Save, which is done by now, or Discard.
ipcMain.on('lumeton:quit', (event) => {
  if (isEditorPage(event.sender)) quitWithoutAsking();
});

ipcMain.on('lumeton:showPath', (_event, reported) => {
  if (reported !== null && (typeof reported !== 'string' || !path.isAbsolute(reported))) {
    console.error(`Ignored show path from the UI, not an absolute path: ${String(reported)}`);
    return;
  }
  showPath = reported;
});

/** With the stack, which tells where it happened. */
function errorText(err) {
  return err instanceof Error ? (err.stack ?? err.message) : String(err);
}

process.on('uncaughtException', (err) => {
  console.error(err);
  try {
    showOops(`uncaughtException: ${errorText(err)}`);
  } catch (e) {
    console.error(e);
  }
});

process.on('unhandledRejection', (reason) => {
  console.error(reason);
  try {
    showOops(`unhandledRejection: ${errorText(reason)}`);
  } catch (e) {
    console.error(e);
  }
});

// A second start would find the port taken and talk to the first host.
if (!app.requestSingleInstanceLock()) {
  app.exit(0);
}

/** Also brings back a dead window. */
function showLastUsedWindow() {
  const win = oopsWindow ?? lastUsedEditorWindow();
  if (!win) return;
  if (win.isMinimized()) win.restore();
  win.focus();
  if (win.webContents.isCrashed()) win.webContents.reload();
}

// A double click on a file while the app runs starts it a second time. The first instance gets the command
// line here.
app.on('second-instance', (_event, argv, workingDirectory) => {
  const file = openedFileArgument(argv, workingDirectory);
  if (file) openFileInUi(file);
  showLastUsedWindow();
});

// A Mac names the file of a double click here, at the start before the app is ready.
app.on('open-file', (event, file) => {
  event.preventDefault();
  if (!namesOpenedFile(file)) return;
  const starting = uiLoadTarget === null && hostProcess === null;
  if (starting && isShowFile(file)) showPath = file;
  else openFileInUi(file);
  showLastUsedWindow();
});

app
  .whenReady()
  .then(async () => {
    session.defaultSession.setPermissionRequestHandler((_c, _p, callback) => callback(false));
    session.defaultSession.setPermissionCheckHandler(() => false);
    registerDesktopIpc();
    installApplicationMenu();
    followNetworks();

    const vite = viteDevUrl();
    if (vite) {
      // For work on the UI only. To connect, start the host with `--dev-origin <this URL>`, because it
      // accepts no other page.
      startLine = null;
      startEditor(vite);
      return;
    }

    // Their own origin is `file://`, like that of any page saved on this computer, which must not reach the host.
    session.defaultSession.webRequest.onBeforeSendHeaders(
      { urls: [`${HOST_WS_URL}/*`] },
      ({ requestHeaders }, callback) =>
        callback({ requestHeaders: { ...requestHeaders, Origin: DESKTOP_ORIGIN } }),
    );

    // The Flatpak has settings of its own, so beside another package it does not count as a second start.
    // Its window would show the show of the first Lumeton.
    if (process.platform === 'linux' && (await hostAnswers())) {
      await dialog.showMessageBox({
        type: 'warning',
        title: 'Lumeton',
        message: 'Lumeton is already running',
        detail: 'Only one can run at a time. Close the other one, then start this one again.',
        buttons: ['OK'],
        noLink: true,
      });
      quitWithoutAsking();
      return;
    }
    if (IS_MAC) await askForDocuments();
    const uiIndex = resolveUiIndex();
    // Both at once: the window shows what the host is doing.
    const listens = spawnHost();
    startEditor(uiIndex);
    await listens;
  })
  .catch((err) => {
    console.error(err);
    try {
      showOops(errorText(err));
      // Without a host they stay empty. The Oops window is open already, so Lumeton does not end here.
      for (const win of [...editorWindows]) win.destroy();
      // No new window either, and a double-clicked show waits for the restart.
      uiLoadTarget = null;
      installApplicationMenu();
    } catch {
      app.quit();
    }
  });

// With the lock on or unsaved changes, Ctrl+Q asks in the last used window, whose answer quits again.
app.on('before-quit', (event) => {
  const win = lastUsedEditorWindow();
  if (quitAnswered || !(locked || showUnsaved) || !win) return;
  event.preventDefault();
  askBeforeClosing(win, 'app');
});

// The app waits for the host, so the DMX outputs are closed before the process ends.
let hostStopped = false;
app.on('will-quit', (event) => {
  if (hostStopped) return;
  event.preventDefault();
  void stopHost().then(() => {
    hostStopped = true;
    // If the host is already gone, this runs inside the event, where Electron ignores a new quit and the app
    // would stay without a window.
    setImmediate(() => app.quit());
  });
});
app.on('window-all-closed', () => app.quit());
