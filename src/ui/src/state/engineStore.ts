import { createStore, type StoreApi } from 'zustand/vanilla';
import type {
  AudioMessage,
  LibraryEffectMessage,
  LibraryFixtureTypeMessage,
  LibraryMessage,
  LibraryStageMessage,
} from '../protocol/engineConnection';
import type {
  Catalog,
  Effect,
  FactoryTrees,
  FixturePatch,
  FixtureTypeWarning,
  FixtureType,
  BrokenLibraryFile,
  LibraryKindFolder,
  LibraryTrees,
  GroupsOnStage,
  RemovalBlock,
  SessionState,
  Show,
  ShowMessage,
  SourceFileState,
  MissingPin,
  Stage,
} from '../protocol/wireTypes';
import {
  controlTargetKey,
  mixerTargetKey,
  type ControlDrafts,
  type ControlTarget,
  type ControlValue,
  type MixerDrafts,
  type MixerTarget,
} from '../show/liveControls';
import type { GoboPictures } from '../show/fixtureDrawing';
import { libraryEntryNames, movedIds } from '../lib/libraryTrees';
import { pickFields } from '../lib/pickFields';
import { keepUnchanged } from './keepUnchanged';

/** `sourceFile` is null for a type that was not imported. */
export interface LibraryFixtureType {
  readonly fixtureType: FixtureType;
  readonly sourceFile: SourceFileState | null;
  readonly factoryGobos: GoboPictures;
}

/**
 * What the engine has published. Changes only when the engine sends, except for the drafts, which hold the
 * values of a gesture until the next show.
 */
export interface EngineState {
  readonly catalog: Catalog;
  readonly libraryFactory: FactoryTrees;
  readonly libraryUser: LibraryTrees;
  /**
   * Errors in the library apart from broken files, e.g. a folder that could not be listed. Each is logged
   * once.
   */
  readonly libraryFileErrors: readonly string[];
  /** Files that hold no entry. Each is logged once. */
  readonly libraryBrokenFiles: readonly BrokenLibraryFile[];
  readonly libraryUserFolders: readonly LibraryKindFolder[];
  /**
   * The last answer to `library.read` for an effect. Null when the library does not list it. Its name follows
   * the entry.
   */
  readonly libraryEffect: Effect | null;
  /**
   * The last answer to `library.read` for a fixture type. Null when the library does not list it. Its name
   * follows the entry.
   */
  readonly libraryFixtureType: LibraryFixtureType | null;
  /**
   * The last answer to `library.read` for a stage, with an empty show setup. Null when the library does not
   * list it. Its name follows the entry.
   */
  readonly libraryStage: Stage | null;
  readonly show: Show;
  readonly session: SessionState;
  /** Inputs that need a wire before the effect gives light. */
  readonly missingPins: readonly MissingPin[];
  readonly fixturePatches: readonly FixturePatch[];
  readonly fixtureTypeWarnings: readonly FixtureTypeWarning[];
  /** Whether each file is on this computer, and the pictures of its gobos. */
  readonly sourceFiles: readonly SourceFileState[];
  /** By type. Without an entry the file is not on this computer. */
  readonly sourceOfferCounts: ShowMessage['sourceOfferCounts'];
  /** The gobo pictures of the types without a source file. */
  readonly factoryGobos: GoboPictures;
  /** They play without sound. */
  readonly programsWithoutAudioFile: readonly string[];
  /** Ask `deleteBlockedReason` instead. */
  readonly removalBlocks: readonly RemovalBlock[];
  /** The box, the members and the capabilities of the groups on every stage. */
  readonly groupsOnStages: readonly GroupsOnStage[];
  /** By program id, see `show/tempoMap.ts`. */
  readonly tempoMaps: ShowMessage['tempoMaps'];
  /**
   * Counts the published shows. The engine publishes at the end of every gesture, even an unchanged show, so
   * views can use this to drop a drag.
   */
  readonly showPublishCount: number;
  readonly audioPeaks: readonly number[];
  /** Null while the active program has no readable audio. */
  readonly audioDurationSeconds: number | null;
  /** Values of a running gesture, until the engine publishes them. */
  readonly controlDrafts: ControlDrafts;
  /** The same for the mixer. */
  readonly mixerDrafts: MixerDrafts;
}

export type EngineStore = StoreApi<EngineState>;

/** Everything a client needs before its first command. */
export interface EngineGreeting {
  catalog: Catalog;
  library: LibraryMessage;
  show: ShowMessage;
}

export function createEngineStore({ catalog, library, show }: EngineGreeting): EngineStore {
  return createStore<EngineState>(() => ({
    catalog,
    libraryFactory: library.factory,
    libraryUser: library.user,
    libraryFileErrors: library.fileErrors,
    libraryBrokenFiles: library.brokenFiles,
    libraryUserFolders: library.userFolders,
    libraryEffect: null,
    libraryFixtureType: null,
    libraryStage: null,
    ...pickFields(show, SHOW_FIELDS),
    showPublishCount: 0,
    audioPeaks: [],
    audioDurationSeconds: null,
    controlDrafts: {},
    mixerDrafts: {},
  }));
}

const SHOW_FIELDS = [
  'show',
  'session',
  'missingPins',
  'fixturePatches',
  'fixtureTypeWarnings',
  'sourceFiles',
  'sourceOfferCounts',
  'factoryGobos',
  'programsWithoutAudioFile',
  'removalBlocks',
  'groupsOnStages',
  'tempoMaps',
] as const satisfies readonly (keyof EngineState & keyof ShowMessage)[];

/** Unchanged parts keep their object, so their readers do not render again. */
export function applyShow(store: EngineStore, message: ShowMessage) {
  store.setState((s) => ({
    ...keepUnchanged(pickFields(s, SHOW_FIELDS), pickFields(message, SHOW_FIELDS)),
    showPublishCount: s.showPublishCount + 1,
    controlDrafts: unreleased(s.controlDrafts),
    mixerDrafts: unreleased(s.mixerDrafts),
  }));
}

export function applyLibrary(store: EngineStore, listing: LibraryMessage) {
  const library = { libraryFactory: listing.factory, libraryUser: listing.user };
  const names = libraryEntryNames(library);
  const idNow = movedIds(listing.moved);
  store.setState((s) => ({
    ...library,
    libraryFileErrors: listing.fileErrors,
    libraryBrokenFiles: keepUnchanged(s.libraryBrokenFiles, listing.brokenFiles),
    libraryUserFolders: keepUnchanged(s.libraryUserFolders, listing.userFolders),
    libraryEffect: s.libraryEffect && listed(s.libraryEffect, idNow, names),
    libraryFixtureType: listedLibraryFixtureType(s.libraryFixtureType, idNow, names),
    libraryStage: s.libraryStage && listed(s.libraryStage, idNow, names),
  }));
}

/** Follows a rename or a move of the entry, and returns null once it is gone. */
function listed<Read extends { readonly id: string; readonly name: string }>(
  read: Read,
  idNow: (id: string) => string,
  names: ReadonlyMap<string, string>,
): Read | null {
  const id = idNow(read.id);
  const name = names.get(id);
  if (name === undefined) return null;
  return id === read.id ? read : { ...read, id, name };
}

/** `listed` for a fixture type. */
function listedLibraryFixtureType(
  read: LibraryFixtureType | null,
  idNow: (id: string) => string,
  names: ReadonlyMap<string, string>,
): LibraryFixtureType | null {
  const fixtureType = read && listed(read.fixtureType, idNow, names);
  if (!read || !fixtureType) return null;
  return fixtureType === read.fixtureType ? read : { ...read, fixtureType };
}

export function applyLibraryEffect(store: EngineStore, message: LibraryEffectMessage) {
  store.setState({ libraryEffect: message.effect });
}

export function applyLibraryFixtureType(store: EngineStore, message: LibraryFixtureTypeMessage) {
  const { fixtureType, sourceFile, factoryGobos } = message;
  store.setState({ libraryFixtureType: { fixtureType, sourceFile, factoryGobos } });
}

export function applyLibraryStage(store: EngineStore, message: LibraryStageMessage) {
  store.setState({ libraryStage: message.stage });
}

/** Undefined while `patch` shows the active stage. */
export function openLibraryStageOf(
  state: Pick<EngineState, 'libraryStage'>,
  openLibraryStageId: string | null,
): Stage | undefined {
  const stage = state.libraryStage;
  return stage && stage.id === openLibraryStageId ? stage : undefined;
}

/** Undefined while `patch › type` shows a type of the stage. */
export function openLibraryFixtureTypeOf(
  state: Pick<EngineState, 'libraryFixtureType'>,
  openLibraryFixtureTypeId: string | null,
): FixtureType | undefined {
  const fixtureType = state.libraryFixtureType?.fixtureType;
  return fixtureType && fixtureType.id === openLibraryFixtureTypeId ? fixtureType : undefined;
}

/** Undefined while the graph shows an effect of the show. */
export function openLibraryEffectOf(
  state: Pick<EngineState, 'libraryEffect'>,
  openLibraryEffectId: string | null,
): Effect | undefined {
  const effect = state.libraryEffect;
  return effect && effect.id === openLibraryEffectId ? effect : undefined;
}

export function applyAudio(store: EngineStore, audio: AudioMessage) {
  store.setState({ audioPeaks: audio.peaks, audioDurationSeconds: audio.durationSeconds });
}

export function setControlDraft(store: EngineStore, target: ControlTarget, value: ControlValue) {
  store.setState((s) => ({
    controlDrafts: {
      ...s.controlDrafts,
      [controlTargetKey(target)]: { target, value, released: false },
    },
  }));
}

export function setMixerDraft(store: EngineStore, target: MixerTarget, value: number) {
  store.setState((s) => ({
    mixerDrafts: { ...s.mixerDrafts, [mixerTargetKey(target)]: { value, released: false } },
  }));
}

/** After the end of a gesture the next show carries every draft. */
export function releaseControlDrafts(store: EngineStore) {
  store.setState((s) => {
    const all = [...Object.values(s.controlDrafts), ...Object.values(s.mixerDrafts)];
    if (all.every((draft) => draft.released)) return {};
    return { controlDrafts: released(s.controlDrafts), mixerDrafts: released(s.mixerDrafts) };
  });
}

/** The drafts that a new show does not contain. */
function unreleased<T extends { released: boolean }>(
  drafts: Readonly<Record<string, T>>,
): Readonly<Record<string, T>> {
  return Object.fromEntries(Object.entries(drafts).filter(([, draft]) => !draft.released));
}

function released<T extends { released: boolean }>(
  drafts: Readonly<Record<string, T>>,
): Readonly<Record<string, T>> {
  return Object.fromEntries(
    Object.entries(drafts).map(([key, draft]) => [key, { ...draft, released: true }]),
  );
}
