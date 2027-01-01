// Tests one package the way a user gets it: installs it, opens the demo show, checks that it computes light,
// takes a picture, quits and removes it.
//
//   node tools/app-test.mjs <package> <folder for the picture and the log>
//
// Only for a throwaway machine such as a CI runner, because it installs Lumeton and writes to Documents.
// Linux needs a display (`xvfb-run`). It never enables a DMX output.

import { execFileSync, spawn } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const APP_ID = 'lighting.lumeton.Lumeton';
/** As in `src/ui/electron/main.cjs`. */
const HOST_PORT = 9847;
/** For the debugging protocol of Chromium. */
const DEBUG_PORT = 9333;

const repo = fileURLToPath(new URL('..', import.meta.url));
const uiFolder = path.join(repo, 'src/ui');
const version = JSON.parse(fs.readFileSync(path.join(uiFolder, 'package.json'), 'utf8')).version;
const builderConfig = fs.readFileSync(path.join(uiFolder, 'electron-builder.yml'), 'utf8');
/** The file extensions that the installer and the Flatpak register. */
const endings = [...builderConfig.matchAll(/^ {2}- ext: (\w+)$/gm)].map(([, ending]) => ending);

const [packageFile, outputFolder] = process.argv.slice(2).map((file) => path.resolve(file));
const lumetonFolder = path.join(os.homedir(), 'Documents', 'Lumeton');
const show = path.join(lumetonFolder, 'Shows', 'demo.lum');

function check(isTrue, otherwise) {
  if (!isTrue) throw new Error(otherwise);
}

function output(command, ...args) {
  return execFileSync(command, args, { encoding: 'utf8' }).trim();
}

const pause = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

/** Repeats `question` until it returns something. Errors count as no answer. */
async function until(what, question, seconds = 60) {
  const end = Date.now() + seconds * 1000;
  let reason = '';
  while (Date.now() < end) {
    try {
      const answer = await question();
      if (answer) return answer;
    } catch (error) {
      reason = ` (${error.message})`;
    }
    await pause(100);
  }
  throw new Error(`${what}: not within ${seconds} s${reason}`);
}

// `install` returns the command that opens the show with Lumeton. For an installed package it is the one the
// system uses for a double-click. On a Mac that is `openShow`, once Lumeton runs.

const windowsZip = {
  folder: path.join(os.tmpdir(), 'Lumeton-windows'),
  install() {
    fs.mkdirSync(this.folder);
    // Git for Windows brings a `tar` of its own, which reads no ZIP.
    const tar = path.join(process.env.SystemRoot, 'System32', 'tar.exe');
    output(tar, '-xf', packageFile, '-C', this.folder);
    return [path.join(this.folder, 'lumeton.exe'), show];
  },
  remove() {
    fs.rmSync(this.folder, { recursive: true, maxRetries: 10 });
  },
  logFolder: () => path.join(process.env.LOCALAPPDATA, 'lumeton', 'logs'),
};

const windowsInstaller = {
  /** From the registry of the current user. */
  openCommand(ending) {
    const valueOf = (key) =>
      output('reg', 'query', `HKCU\\Software\\Classes\\${key}`, '/ve').match(/REG_SZ\s+(.*)/)[1];
    // electron-builder puts no quotes around the program.
    const command = valueOf(`${valueOf(`.${ending}`)}\\shell\\open\\command`);
    return command.match(/^(.+\.exe) "%1"$/)[1];
  },
  isRegistered(ending) {
    try {
      return Boolean(this.openCommand(ending));
    } catch {
      return false;
    }
  },
  async install() {
    // Without admin rights. `runas` does not wait for the installer.
    output('runas', '/trustlevel:0x20000', `"${packageFile}" /S`);
    // The endings come last, after thousands of small files.
    const [exe, ...others] = await until(
      'the installer registers every ending',
      () => endings.map((ending) => this.openCommand(ending)),
      300,
    );
    check(
      others.every((other) => other === exe),
      `The endings open with different programs: ${[exe, ...others]}`,
    );
    this.folder = path.dirname(exe);
    check(
      this.folder.startsWith(process.env.LOCALAPPDATA),
      `Installed for everyone, not for this user: ${this.folder}`,
    );
    const copy = path.join(process.env.LOCALAPPDATA, 'lumeton-updater');
    await until('the installer removes the copy of itself', () => !fs.existsSync(copy));
    return [exe, show];
  },
  async remove() {
    // The uninstaller runs in the background and removes the registry keys last.
    output(path.join(this.folder, 'Uninstall lumeton.exe'), '/S');
    await until('the uninstaller removes the program and its endings', () => {
      return !fs.existsSync(this.folder) && !endings.some((ending) => this.isRegistered(ending));
    });
  },
  logFolder: windowsZip.logFolder,
};

const appImage = {
  install() {
    fs.chmodSync(packageFile, 0o755);
    return [packageFile, show];
  },
  remove() {},
  logFolder: () => path.join(os.homedir(), '.local/share/lumeton/logs'),
};

const flatpak = {
  install() {
    output('flatpak', 'install', '--user', '--noninteractive', packageFile);
    const exports = path.join(os.homedir(), '.local/share/flatpak/exports/share');
    process.env.XDG_DATA_DIRS = `${exports}:/usr/local/share:/usr/share`;
    for (const ending of endings) {
      const file = path.join(outputFolder, `file.${ending}`);
      fs.writeFileSync(file, '{}');
      const facts = output('gio', 'info', '--attributes=standard::content-type', file);
      const type = facts.match(/standard::content-type: (.*)/)[1];
      const openers = output('gio', 'mime', type);
      check(openers.includes(`${APP_ID}.desktop`), `.${ending} (${type}): ${openers}`);
      fs.rmSync(file);
    }
    const entry = fs.readFileSync(path.join(exports, 'applications', `${APP_ID}.desktop`), 'utf8');
    // `flatpak run ... lighting.lumeton.Lumeton @@u %U @@`
    const words = entry.match(/^Exec=(.*)$/m)[1].split(' ');
    return words.map((word) => (word === '%U' ? pathToFileURL(show).href : word));
  },
  remove: () => output('flatpak', 'uninstall', '--user', '--noninteractive', APP_ID),
  logFolder: () => path.join(os.homedir(), '.var/app', APP_ID, 'data/lumeton/logs'),
};

const macApp = {
  app: '/Applications/Lumeton.app',
  install() {
    const volume = path.join(os.tmpdir(), 'lumeton-dmg');
    output('hdiutil', 'attach', packageFile, '-nobrowse', '-readonly', '-mountpoint', volume);
    output('ditto', path.join(volume, 'Lumeton.app'), this.app);
    output('hdiutil', 'detach', volume, '-force');
    output('codesign', '--verify', '--deep', '--strict', this.app);
    // An Apple chip also runs programs for Intel, only slower, so a wrong package would go unnoticed.
    const program = path.join(this.app, 'Contents/MacOS/Lumeton');
    const chip = process.arch === 'arm64' ? 'arm64' : 'x86_64';
    for (const file of [program, path.join(this.app, 'Contents/Resources/lumeton')]) {
      const built = output('lipo', '-archs', file);
      check(built === chip, `${file} is built for ${built}, not for ${chip}`);
    }
    // Started by the test, Lumeton has the rights of the runner. Opened like by a user, it would wait for an
    // answer to the question about Documents.
    return [program];
  },
  /** Like a double-click; the system knows the app by now, because it runs. */
  openShow: () => output('open', show),
  remove() {
    fs.rmSync(this.app, { recursive: true });
  },
  logFolder: () => path.join(os.homedir(), 'Library/Logs/Lumeton'),
};

/** The switches for Chromium must come before the file. */
function start([program, ...args], ...switches) {
  const app = args.indexOf(APP_ID) + 1;
  const child = spawn(program, args.toSpliced(app, 0, ...switches), { stdio: 'inherit' });
  child.ended = new Promise((resolve, reject) => {
    child.on('error', reject);
    child.on('exit', (code, signal) => resolve(code ?? signal));
  });
  // `endOf` reports the error; without this it would count as unhandled until then.
  child.ended.catch(() => {});
  return child;
}

/** Waits for the end and fails on an error code. */
async function endOf(child, what) {
  const late = pause(60_000).then(() => 'still running after 60 s');
  const end = await Promise.race([child.ended, late]);
  check(end === 0, `${what} ended with ${end}`);
}

/** The window of Lumeton through the debugging port. */
class Window {
  static async open() {
    const pages = await (await fetch(`http://127.0.0.1:${DEBUG_PORT}/json`)).json();
    const page = pages.find(({ type }) => type === 'page');
    if (!page) return null;
    const window = new Window();
    window.socket = new WebSocket(page.webSocketDebuggerUrl);
    await new Promise((resolve, reject) => {
      window.socket.onopen = resolve;
      window.socket.onerror = () => reject(new Error('no connection to the window'));
    });
    return window;
  }

  request(method, params) {
    return new Promise((resolve) => {
      this.socket.onmessage = ({ data }) => resolve(JSON.parse(data).result);
      this.socket.send(JSON.stringify({ id: 1, method, params }));
    });
  }

  async evaluate(expression) {
    const { result, exceptionDetails } = await this.request('Runtime.evaluate', {
      expression,
      awaitPromise: true,
      returnByValue: true,
    });
    check(!exceptionDetails, `${expression}: ${JSON.stringify(exceptionDetails)}`);
    return result.value;
  }

  async takePicture(file) {
    const { data } = await this.request('Page.captureScreenshot', { format: 'png' });
    fs.writeFileSync(file, Buffer.from(data, 'base64'));
  }
}

/** Plays the show over the WebSocket until the light changes, and leaves it on. */
async function seeLight() {
  const engine = new WebSocket(`ws://127.0.0.1:${HOST_PORT}`);
  let openShow = null;
  const lights = new Set();
  engine.onmessage = ({ data }) => {
    const message = JSON.parse(data);
    if (message.type === 'show') openShow = message.show;
    if (message.type === 'live' && message.playing) {
      // Only colors, because a head that moves in the dark is no light.
      const lamps = message.previews.flatMap((fixture) => fixture.lights);
      const colors = lamps.flatMap(({ color }) => [color.r, color.g, color.b]);
      if (colors.some((value) => value > 0)) lights.add(colors.join());
    }
  };
  const names = JSON.parse(fs.readFileSync(show, 'utf8')).show.programs.map(({ name }) => name);
  await until('the engine sends the demo show', () => {
    return openShow?.programs.map(({ name }) => name).join() === names.join();
  });
  // At beat 40 of the first program all lamps are on.
  for (const body of [{ kind: 'seek', beat: 40 }, { kind: 'play' }]) {
    engine.send(JSON.stringify({ formatVersion: 1, type: 'console', body }));
  }
  await until('the light moves', () => lights.size > 10);
  engine.close();
}

const kind = [
  ['-windows.zip', windowsZip],
  ['-windows-setup.exe', windowsInstaller],
  ['.AppImage', appImage],
  ['.flatpak', flatpak],
  ['.dmg', macApp],
].find(([ending]) => packageFile?.endsWith(ending))?.[1];
if (!kind || !outputFolder) {
  console.error('Usage: node tools/app-test.mjs <package> <folder for the picture and the log>');
  process.exit(2);
}
if (fs.existsSync(lumetonFolder)) {
  console.error(`${lumetonFolder} is there: this computer belongs to somebody who uses Lumeton.`);
  process.exit(2);
}
fs.mkdirSync(outputFolder, { recursive: true });
fs.mkdirSync(path.dirname(show), { recursive: true });
fs.copyFileSync(path.join(repo, 'assets/shows/demo.lum'), show);

let window = null;
try {
  const command = await kind.install();
  console.log(`Starting ${command.join(' ')}`);
  const started = Date.now();
  const lumeton = start(command, `--remote-debugging-port=${DEBUG_PORT}`);
  window = await until('the window opens', () => Window.open());
  await until('the editor shows', () =>
    window.evaluate(
      "document.visibilityState === 'visible' && !!document.querySelector('.workspace-tab')",
    ),
  );
  console.log(`The window was open after ${((Date.now() - started) / 1000).toFixed(1)} s`);

  kind.openShow?.();
  await seeLight();
  // A second start only hands over to the first and must not touch its files, so the version is read from a
  // file beside the program.
  await endOf(start(command), 'The second start');
  const about = await window.evaluate('lumetonDesktop.aboutLumeton()');
  check(about.version.startsWith(version), `Shows version ${about.version}, is ${version}`);
  await window.takePicture(path.join(outputFolder, 'window.png'));

  // Delayed, so that this request still gets its answer.
  await window.evaluate('setTimeout(() => window.close())');
  await endOf(lumeton, 'Lumeton');
  await kind.remove();
  check(fs.existsSync(show), `Removing Lumeton took ${show} away`);
  console.log(`${path.basename(packageFile)} works`);
} catch (error) {
  console.error(error);
  await window?.takePicture(path.join(outputFolder, 'window.png')).catch(() => {});
  process.exitCode = 1;
} finally {
  const log = path.join(kind.logFolder(), 'host.log');
  if (fs.existsSync(log)) fs.copyFileSync(log, path.join(outputFolder, 'host.log'));
}
// A Lumeton that is still running would keep the test alive.
process.exit();
