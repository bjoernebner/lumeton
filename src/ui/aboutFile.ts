import { execFileSync } from 'node:child_process';
import { readdirSync, readFileSync, statSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import type { Plugin } from 'vite';

/**
 * Writes `about.json` beside the UI bundle, for `Help › About Lumeton`: the version of the build, the license of
 * Lumeton and those of every third-party library that ships. The lists come from the package managers, so they cannot
 * go stale.
 */
export function aboutFile(): Plugin {
  return {
    name: 'lumeton-about-file',
    apply: 'build',
    generateBundle(_options, bundle) {
      const moduleIds = Object.values(bundle).flatMap((item) =>
        item.type === 'chunk' ? item.moduleIds : [],
      );
      const about: LumetonAboutFile = {
        version: buildVersion(),
        licenseTexts: licenseTexts(REPO_ROOT),
        engine: [rustStandardLibrary(), ...rustLibraries()].sort(byName),
        ui: npmLibraries(moduleIds),
        library: fixtureLibraries(),
      };
      this.emitFile({
        type: 'asset',
        fileName: 'about.json',
        source: JSON.stringify(about),
      });
      this.emitFile({
        type: 'asset',
        fileName: RUST_LICENSES,
        source: readFileSync(
          path.join(printedByRustc('--print', 'sysroot'), 'share/doc/rust/COPYRIGHT-library.html'),
          'utf8',
        ),
      });
    },
  };
}

interface ThirdPartyLibrary {
  name: string;
  version: string;
  license: string;
  licenseTexts: string[];
}

interface LumetonAboutFile {
  version: string;
  licenseTexts: string[];
  engine: ThirdPartyLibrary[];
  ui: ThirdPartyLibrary[];
  library: ThirdPartyLibrary[];
}

const UI_ROOT = fileURLToPath(new URL('.', import.meta.url));
const REPO_ROOT = path.resolve(UI_ROOT, '../..');
/** Here `rust-toolchain.toml` names the Rust version. */
const RUST_ROOT = path.resolve(UI_ROOT, '..');

/** The version from `package.json` and the commit of this build. */
function buildVersion(): string {
  const manifest = JSON.parse(
    readFileSync(path.join(UI_ROOT, 'package.json'), 'utf8'),
  ) as NpmPackage;
  return `${manifest.version}+${commitOf(REPO_ROOT)}`;
}

function commitOf(folder: string): string {
  return execFileSync('git', ['rev-parse', '--short=7', 'HEAD'], { cwd: folder }).toString().trim();
}

/** LICENSE, LICENSE-MIT, COPYING, NOTICE and so on. */
const LICENSE_FILE = /^(licen[cs]e|copying|notice|unlicense)/i;

function licenseTexts(folder: string): string[] {
  return readdirSync(folder)
    .filter((name) => LICENSE_FILE.test(name))
    .sort()
    .map((name) => path.join(folder, name))
    .filter((file) => statSync(file).isFile())
    .map((file) => readFileSync(file, 'utf8'));
}

/** Beside `about.json`, because it is as long as all the other texts together. */
const RUST_LICENSES = 'licenses/rust-standard-library.html';

/** Every Rust program holds it, but cargo does not name it. */
function rustStandardLibrary(): ThirdPartyLibrary {
  return {
    name: 'Rust standard library',
    version: printedByRustc('--version').replace(/^rustc (\S+).*$/, '$1'),
    license: 'MIT OR Apache-2.0',
    licenseTexts: [
      `The license texts of it and of the libraries in it are in the folder of Lumeton, in resources/ui/${RUST_LICENSES}.`,
    ],
  };
}

function printedByRustc(...args: string[]): string {
  return execFileSync('rustc', args, { cwd: RUST_ROOT }).toString().trim();
}

/** The targets Lumeton ships for. GitHub builds Windows with msvc, the build box with gnu. */
const RUST_TARGETS = [
  'x86_64-unknown-linux-gnu',
  'x86_64-pc-windows-msvc',
  'x86_64-pc-windows-gnu',
  'aarch64-apple-darwin',
  'x86_64-apple-darwin',
];

interface CargoPackage {
  id: string;
  name: string;
  version: string;
  license: string | null;
  license_file: string | null;
  manifest_path: string;
}

interface CargoMetadata {
  packages: CargoPackage[];
  workspace_members: string[];
  resolve: {
    nodes: {
      id: string;
      deps: { pkg: string; dep_kinds: { kind: string | null }[] }[];
    }[];
  };
}

/** Without Lumeton's own crates. */
function rustLibraries(): ThirdPartyLibrary[] {
  const libraries = new Map<string, ThirdPartyLibrary>();
  for (const target of RUST_TARGETS) {
    const output = execFileSync(
      'cargo',
      ['metadata', '--format-version', '1', '--locked', '--filter-platform', target],
      { cwd: RUST_ROOT, maxBuffer: 256 * 1024 * 1024 },
    );
    const metadata = JSON.parse(output.toString()) as CargoMetadata;
    const packages = new Map(metadata.packages.map((item) => [item.id, item]));
    const nodes = new Map(metadata.resolve.nodes.map((node) => [node.id, node]));
    const own = new Set(metadata.workspace_members);
    const host = metadata.packages.find((item) => item.name === 'lumeton-host');
    if (!host) throw new Error('cargo metadata names no package lumeton-host');
    const linked = new Set<string>();
    const waiting = [host.id];
    while (waiting.length > 0) {
      const id = waiting.pop();
      if (id === undefined || linked.has(id)) continue;
      linked.add(id);
      for (const dep of nodes.get(id)?.deps ?? []) {
        // Build scripts and tests do not ship.
        if (dep.dep_kinds.some((kind) => kind.kind === null)) waiting.push(dep.pkg);
      }
    }
    for (const id of linked) {
      const crate = packages.get(id);
      if (!crate || own.has(id)) continue;
      libraries.set(`${crate.name}@${crate.version}`, {
        name: crate.name,
        version: crate.version,
        license: crateLicense(crate),
        licenseTexts: [...sourceOfCrate(crate), ...crateLicenseTexts(crate)],
      });
    }
  }
  return [...libraries.values()].sort(byName);
}

function crateLicense(crate: CargoPackage): string {
  if (crate.license) return crate.license;
  if (crate.license_file) return `see ${crate.license_file}`;
  throw new Error(`Crate ${crate.name} ${crate.version} declares no license.`);
}

/** The MPL and the GPL ask a program to say where the source of the crate is. */
function sourceOfCrate(crate: CargoPackage): string[] {
  if (!/MPL-2\.0|GPL-/.test(crate.license ?? '')) return [];
  return [`Source code: https://crates.io/crates/${crate.name}/${crate.version}`];
}

/** Texts from the repositories of crates whose packages have none. */
const CRATE_LICENSES = path.join(REPO_ROOT, 'assets/licenses/crates');

/** The folder `symphonia` also holds for `symphonia-core` and the others of its repository. */
function crateLicenseTexts(crate: CargoPackage): string[] {
  const texts = licenseTexts(path.dirname(crate.manifest_path));
  if (texts.length > 0) return texts;
  const folder = readdirSync(CRATE_LICENSES).find(
    (name) => crate.name === name || crate.name.startsWith(`${name}-`),
  );
  if (!folder) {
    throw new Error(
      `Crate ${crate.name} ${crate.version} has no license text. Add it to assets/licenses/crates.`,
    );
  }
  return licenseTexts(path.join(CRATE_LICENSES, folder));
}

interface NpmPackage {
  name: string;
  version: string;
  license?: string;
}

/** The packages whose modules are in the bundle, and Electron. */
function npmLibraries(moduleIds: readonly string[]): ThirdPartyLibrary[] {
  const folders = new Set<string>([path.join(UI_ROOT, 'node_modules', 'electron')]);
  for (const id of moduleIds) {
    const folder = packageFolder(id);
    if (folder) folders.add(folder);
  }
  return [...folders]
    .map((folder) => {
      const manifest = JSON.parse(
        readFileSync(path.join(folder, 'package.json'), 'utf8'),
      ) as NpmPackage;
      if (!manifest.license) {
        throw new Error(`Package ${manifest.name} ${manifest.version} declares no license.`);
      }
      return {
        name: manifest.name,
        version: manifest.version,
        license: manifest.license,
        licenseTexts: [
          ...licenseTexts(folder),
          ...(manifest.name === 'electron' ? [PARTS_OF_ELECTRON] : []),
        ],
      };
    })
    .sort(byName);
}

/** Its npm package names only the license of Electron itself. The texts of the rest are 19 MB. */
const PARTS_OF_ELECTRON = [
  'Electron contains Chromium, Node.js, FFmpeg and other parts under their own licenses. All of them are in the folder of Lumeton, in LICENSES.chromium.html, on a Mac in Contents/Resources/ui/licenses/chromium.html.',
  'FFmpeg is licensed under the GNU Lesser General Public License, version 2.1 or later. Source code: https://chromium.googlesource.com/chromium/third_party/ffmpeg',
].join('\n\n');

/** What the fixture types of the factory library are made from, with the commit of each. */
function fixtureLibraries(): ThirdPartyLibrary[] {
  const states = JSON.parse(
    readFileSync(path.join(REPO_ROOT, 'tools/fixture-types.json'), 'utf8'),
  ) as Record<'ofl' | 'qlcplus', string>;
  const library = (name: string, key: keyof typeof states, license: string) => ({
    name,
    version: states[key].slice(0, 7),
    license,
    licenseTexts: licenseTexts(path.join(REPO_ROOT, 'assets/licenses', key)),
  });
  return [
    library('Open Fixture Library', 'ofl', 'MIT'),
    library('QLC+ fixtures and gobos', 'qlcplus', 'Apache-2.0'),
  ];
}

/** `@scope/name` or `name`. */
function packageFolder(moduleId: string): string | null {
  // Vite writes module ids with `/`, also on Windows.
  const file = (moduleId.replace(/^\0/, '').split('?')[0] ?? '').replaceAll('\\', '/');
  const marker = '/node_modules/';
  const at = file.lastIndexOf(marker);
  if (at < 0) return null;
  const rest = file.slice(at + marker.length).split('/');
  const depth = rest[0]?.startsWith('@') ? 2 : 1;
  return file.slice(0, at + marker.length) + rest.slice(0, depth).join('/');
}

function byName(one: ThirdPartyLibrary, other: ThirdPartyLibrary): number {
  return one.name.localeCompare(other.name) || one.version.localeCompare(other.version);
}
