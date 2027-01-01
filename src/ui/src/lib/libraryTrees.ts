import type {
  FactoryDevice,
  FactoryMode,
  FactoryTrees,
  LibraryEntry,
  LibraryEntryKind,
  LibraryTree,
  LibraryTrees,
  MovedLibraryEntry,
} from '../protocol/wireTypes';

/** `factory` ships with Lumeton and is read-only. */
export type LibrarySource = 'factory' | 'user';

/** Controller profiles are only listed in the settings. */
export type BrowserLibraryKind = Extract<LibraryEntryKind, 'effect' | 'fixtureType' | 'stage'>;

export interface LibraryListing {
  readonly libraryFactory: FactoryTrees;
  readonly libraryUser: LibraryTrees;
}

const TREE_OF_KIND = {
  effect: 'effects',
  fixtureType: 'fixtureTypes',
  stage: 'stages',
  controllerProfile: 'controllerProfiles',
} as const satisfies Record<LibraryEntryKind, keyof LibraryTrees>;

/** Factory fixture types are not such a tree (see `lib/factoryTypes.ts`). */
export function libraryTreeOf<Kind extends LibraryEntryKind>(
  trees: Readonly<Record<(typeof TREE_OF_KIND)[Kind], LibraryTree>>,
  kind: Kind,
): LibraryTree {
  return trees[TREE_OF_KIND[kind]];
}

/** `folder` is null on the top level. */
export interface PlacedLibraryEntry {
  readonly entry: LibraryEntry;
  readonly folder: string | null;
}

/** Folders first, then the top level, as in the Browser. */
export function placedEntries(tree: LibraryTree): PlacedLibraryEntry[] {
  return [
    ...tree.folders.flatMap((folder) =>
      folder.entries.map((entry) => ({ entry, folder: folder.name })),
    ),
    ...tree.entries.map((entry) => ({ entry, folder: null })),
  ];
}

export function libraryEffects({ libraryFactory, libraryUser }: LibraryListing) {
  return [libraryFactory.effects, libraryUser.effects].flatMap((tree) =>
    placedEntries(tree).flatMap(({ entry }) => (entry.kind === 'effect' ? [entry] : [])),
  );
}

/** Undefined when the library ships no such entry. `folder` is null on the top level. */
export function factoryEntryId(
  { libraryFactory }: Pick<LibraryListing, 'libraryFactory'>,
  kind: 'effect' | 'stage',
  folder: string | null,
  name: string,
): string | undefined {
  const entries = placedEntries(libraryTreeOf(libraryFactory, kind));
  return entries.find((placed) => placed.folder === folder && placed.entry.name === name)?.entry.id;
}

/** The id an entry has after a rename or a move, for the id it had before. */
export function movedIds(moved: readonly MovedLibraryEntry[]): (id: string) => string {
  const now = new Map(moved.map(({ from, to }) => [from, to]));
  return (id) => now.get(id) ?? id;
}

/** By id, which is unique across both libraries. */
export function libraryEntryNames({
  libraryFactory,
  libraryUser,
}: LibraryListing): ReadonlyMap<string, string> {
  const names = new Map<string, string>();
  const { fixtureTypes, ...factoryTrees } = libraryFactory;
  for (const tree of [...Object.values(factoryTrees), ...Object.values(libraryUser)]) {
    for (const { entry } of placedEntries(tree)) names.set(entry.id, entry.name);
  }
  for (const { devices } of fixtureTypes) {
    for (const device of devices) {
      for (const mode of device.modes) names.set(mode.id, factoryTypeName(device, mode));
    }
  }
  return names;
}

/** The same name the engine gives it: `Robin LEDBeam 100 14ch Mode 1`. */
export function factoryTypeName(device: FactoryDevice, mode: FactoryMode): string {
  return `${device.name} ${mode.name}`;
}

/** Identifies a folder row, also for its open state and its name field. */
export function libraryFolderRowKey(
  source: LibrarySource,
  kind: LibraryEntryKind,
  folder: string,
): string {
  return `libraryFolder/${source}/${kind}/${folder}`;
}
