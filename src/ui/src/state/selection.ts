import type { Effect, SessionState, Show, Program, Stage } from '../protocol/wireTypes';
import { OUTPUT_ID } from '../show/effectPins';
import { findCapabilityInstance } from '../show/fixtureDisplay';
import {
  normalizedPicks,
  pickedCapability,
  pickedFixture,
  pickedPart,
  pickTreeOf,
  wholeFixtureIdsIn,
  type Picked,
} from '../show/lampPick';
import { isSceneGroup } from '../show/groupTypes';
import { findMarker } from '../show/programMarkers';
import { activeProgram, activeStage, groupById, groupGridOf } from '../show/showLookup';
import { findTypeNode, type TypeNode } from '../show/typeTree';
import type { LibraryFixtureType } from './engineStore';
import type { SelectingWorkspace, StageMode } from './uiLayout';

/**
 * What is selected in a workspace. With null the Inspector shows the stage, or the open group, effect or
 * fixture type.
 */
export type Selection =
  /** In the time strip of Arrange. */
  | { kind: 'audio'; programId: string }
  /** In the time strip. The Inspector shows nothing for it, because its values are edited at the marker. */
  | { kind: 'marker'; programId: string; markerId: string }
  /** The active stage. */
  | { kind: 'stage' }
  /** Also its track in the program. */
  | { kind: 'group'; groupId: string }
  /** The open effect of the Effect workspace. */
  | { kind: 'effect'; effectId: string }
  /** Read-only. */
  | { kind: 'libraryEffect'; effectId: string }
  /** `zoneId` is null for `All`. */
  | { kind: 'zone'; zoneId: string | null }
  /** In reading order from 0. */
  | { kind: 'cell'; groupId: string; cell: number }
  /** A column in `assign`. */
  | { kind: 'scene'; groupId: string; sceneId: string }
  /** In the timeline or on a pad. */
  | { kind: 'clip'; trackId: string; clipId: string }
  /** The target for Ctrl+V. */
  | { kind: 'emptyPad'; trackId: string; row: number }
  /** `instanceId` is set for a capability, and `partId` if it stands for the part that was clicked. */
  | { kind: 'fixture'; fixtureId: string; instanceId: string | null; partId: string | null }
  /** Fixtures and parts. A single whole fixture is a `fixture`. */
  | { kind: 'lamps'; picks: readonly Picked[] }
  /** A type of the stage or of the library, or a part or capability inside it. */
  | { kind: 'fixtureType'; fixtureTypeId: string; inside: TypeNode | null }
  /** The last one is the primary one. */
  | { kind: 'nodes'; effectId: string; nodeIds: readonly string[] };

const SELECTING_WORKSPACES: readonly SelectingWorkspace[] = [
  'arrange',
  'perform',
  'monitor',
  'effect',
  'patch',
  'assign',
];

/**
 * The workspaces that share a selection of this kind. Clips are not shared, because Arrange and Perform have
 * different ones.
 */
const SHARED_IN: Partial<Record<Selection['kind'], readonly SelectingWorkspace[]>> = {
  group: ['arrange', 'perform', 'assign', 'monitor'],
  cell: ['arrange', 'perform', 'assign'],
  effect: ['arrange', 'perform', 'effect'],
  libraryEffect: ['arrange', 'perform', 'effect'],
  fixture: ['patch', 'monitor'],
  lamps: ['patch', 'monitor'],
};

const sharedWith = (selection: Selection | null, workspace: SelectingWorkspace) =>
  selection !== null && (SHARED_IN[selection.kind]?.includes(workspace) ?? false);

/**
 * The selections of all workspaces after a new one was made in `workspace`. Shared objects are selected
 * everywhere they appear, and a shared selection from before is cleared everywhere.
 */
export function selectionsAfter(
  selections: Readonly<Record<SelectingWorkspace, Selection | null>>,
  workspace: SelectingWorkspace,
  selection: Selection | null,
): Record<SelectingWorkspace, Selection | null> {
  const sharedIn = selection ? (SHARED_IN[selection.kind] ?? []) : [];
  const next = { ...selections };
  for (const other of SELECTING_WORKSPACES) {
    if (other === workspace) next[other] = selection;
    else if (selection && sharedIn.includes(other)) {
      next[other] =
        selection.kind === 'cell' && other !== 'assign'
          ? { kind: 'group', groupId: selection.groupId }
          : selection;
    } else if (sharedWith(next[other], workspace)) next[other] = null;
  }
  return next;
}

/** Library entries under the ids they have now. */
export function selectionsWithIds(
  selections: Readonly<Record<SelectingWorkspace, Selection | null>>,
  idNow: (id: string) => string,
): Record<SelectingWorkspace, Selection | null> {
  const next = { ...selections };
  for (const workspace of SELECTING_WORKSPACES) {
    const selection = next[workspace];
    if (selection?.kind === 'libraryEffect' || selection?.kind === 'nodes') {
      next[workspace] = { ...selection, effectId: idNow(selection.effectId) };
    } else if (selection?.kind === 'fixtureType') {
      next[workspace] = { ...selection, fixtureTypeId: idNow(selection.fixtureTypeId) };
    }
  }
  return next;
}

/** `patch` has one selection for its two views, so not every view shows it. */
function shownInStageMode(selection: Selection, stageMode: StageMode): boolean {
  switch (selection.kind) {
    case 'group':
      return stageMode === 'monitor' || stageMode === 'assign';
    case 'cell':
    case 'scene':
    case 'zone':
      return stageMode === 'assign';
    case 'fixture':
    case 'lamps':
      return stageMode === 'monitor' || stageMode === 'patch';
    case 'fixtureType':
      return stageMode === 'type';
    default:
      return true;
  }
}

/**
 * The selection if the show still has it and the stage mode shows it. `stageMode` is null for workspaces
 * without a stage.
 */
export function shownSelection(
  stored: Selection | null,
  workspace: SelectingWorkspace,
  stageMode: StageMode | null,
  published: PublishedShow,
): Selection | null {
  const selection = existingSelection(stored, workspace, published);
  if (!selection) return null;
  return !stageMode || shownInStageMode(selection, stageMode) ? selection : null;
}

/** The part of `EngineState` that is needed here. */
interface PublishedShow {
  readonly show: Show;
  readonly session: SessionState;
  /** Its nodes can be selected for reading. */
  readonly libraryEffect: Effect | null;
  /** Its content can be selected for reading. */
  readonly libraryFixtureType: LibraryFixtureType | null;
}

/**
 * Without objects that are gone. A cell or row inside an existing object falls back to that object. The
 * stored selection stays, so undo brings it back.
 */
function existingSelection(
  selection: Selection | null,
  workspace: SelectingWorkspace,
  { show, session, libraryEffect, libraryFixtureType }: PublishedShow,
): Selection | null {
  if (!selection) return null;
  const program = activeProgram(show, session);
  const stage = activeStage(show, session);
  switch (selection.kind) {
    case 'audio':
      return selection.programId === program.id ? selection : null;
    case 'marker':
      return selection.programId === program.id && findMarker(program, selection.markerId)
        ? selection
        : null;
    case 'stage':
      return selection;
    case 'group':
      return groupById(show, selection.groupId) ? selection : null;
    case 'effect':
      return show.effects.some((item) => item.id === selection.effectId) ? selection : null;
    case 'libraryEffect':
      return libraryEffect?.id === selection.effectId ? selection : null;
    case 'zone':
      return selection.zoneId === null || show.zones.some((item) => item.id === selection.zoneId)
        ? selection
        : null;
    case 'cell': {
      const { groupId, cell } = selection;
      if (!groupById(show, groupId)) return null;
      const cells = groupGridOf(stage, groupId)?.cells ?? [];
      return cell < cells.length ? selection : { kind: 'group', groupId };
    }
    case 'scene': {
      const group = groupById(show, selection.groupId);
      if (!group) return null;
      return isSceneGroup(group) &&
        group.content.scenes.some((item) => item.id === selection.sceneId)
        ? selection
        : { kind: 'group', groupId: group.id };
    }
    case 'clip':
      return hasClip(program, workspace, selection.trackId, selection.clipId) ? selection : null;
    case 'emptyPad': {
      const track = program.tracks.find((item) => item.id === selection.trackId);
      return track && !track.performClips[selection.row] ? selection : null;
    }
    case 'fixture':
      return existingFixture(selection, stage);
    case 'lamps':
      return existingLamps(selection, stage);
    case 'fixtureType':
      return existingFixtureType(selection, stage, libraryFixtureType);
    case 'nodes': {
      const effect =
        show.effects.find((item) => item.id === selection.effectId) ??
        (libraryEffect?.id === selection.effectId ? libraryEffect : undefined);
      const exists = (id: string) =>
        id === OUTPUT_ID || effect?.nodes.some((node) => node.id === id);
      return effect && selection.nodeIds.every(exists) ? selection : null;
    }
  }
}

function hasClip(
  program: Program,
  workspace: SelectingWorkspace,
  trackId: string,
  clipId: string,
): boolean {
  const track = program.tracks.find((item) => item.id === trackId);
  const clips = workspace === 'perform' ? track?.performClips : track?.arrangementClips;
  return clips?.some((placed) => placed?.clip.id === clipId) ?? false;
}

function existingFixture(
  selection: Extract<Selection, { kind: 'fixture' }>,
  stage: Stage,
): Selection | null {
  const { fixtureId, instanceId } = selection;
  if (!stage.fixtures.some((item) => item.id === fixtureId)) return null;
  if (instanceId === null || findCapabilityInstance(stage.fixtures, instanceId)) {
    return selection;
  }
  return { ...selection, instanceId: null, partId: null };
}

type LampsSelection = Extract<Selection, { kind: 'lamps' }>;

/** The last answer of `existingLamps` per selection. */
const lampsLeft = new WeakMap<LampsSelection, { stage: Stage; left: Selection | null }>();

/** The same input must return the same object, because React renders again for a new one. */
function existingLamps(selection: LampsSelection, stage: Stage): Selection | null {
  const known = lampsLeft.get(selection);
  if (known?.stage === stage) return known.left;
  const left = computedLampsLeft(selection, stage);
  lampsLeft.set(selection, { stage, left });
  return left;
}

function computedLampsLeft(selection: LampsSelection, stage: Stage): Selection | null {
  const picks = normalizedPicks(pickTreeOf(stage), selection.picks);
  // Keeps the object if nothing changed.
  if (JSON.stringify(picks) === JSON.stringify(selection.picks)) return selection;
  return lampsSelection(picks);
}

/** Null without a pick, a `fixture` for one whole fixture, otherwise `lamps`. */
export function lampsSelection(picks: readonly Picked[]): Selection | null {
  const [first] = picks;
  if (!first) return null;
  if (picks.length === 1 && first.kind === 'fixture') {
    return { kind: 'fixture', fixtureId: first.fixtureId, instanceId: null, partId: null };
  }
  return { kind: 'lamps', picks };
}

function existingFixtureType(
  selection: Extract<Selection, { kind: 'fixtureType' }>,
  stage: Stage,
  libraryFixtureType: LibraryFixtureType | null,
): Selection | null {
  const { fixtureTypeId, inside } = selection;
  const fromLibrary = libraryFixtureType?.fixtureType.id === fixtureTypeId;
  const fixtureType = fromLibrary
    ? libraryFixtureType.fixtureType
    : stage.fixtureTypes.find((item) => item.id === fixtureTypeId);
  if (!fixtureType) return null;
  return inside && !findTypeNode(fixtureType, inside) ? { ...selection, inside: null } : selection;
}

const NO_IDS: readonly string[] = [];
const NO_PICKS: readonly Picked[] = [];

export const fixtureIdOf = (s: Selection | null) => (s?.kind === 'fixture' ? s.fixtureId : null);
/** For the stage. A capability stands for its fixture or the clicked part. */
export function picksOf(s: Selection | null): readonly Picked[] {
  if (s?.kind === 'fixture') {
    return [s.partId === null ? pickedFixture(s.fixtureId) : pickedPart(s.fixtureId, s.partId)];
  }
  return s?.kind === 'lamps' ? s.picks : NO_PICKS;
}
/** For the fixture list, where a capability has its own row. */
export const pickedRowsOf = (s: Selection | null): readonly Picked[] =>
  s?.kind === 'fixture' && s.instanceId !== null
    ? [pickedCapability(s.fixtureId, s.instanceId)]
    : picksOf(s);
export const wholeFixtureIdsOf = (s: Selection | null): string[] => wholeFixtureIdsIn(picksOf(s));
export const groupIdOf = (s: Selection | null) => (s?.kind === 'group' ? s.groupId : null);
/** Null for `All`, undefined without a selected zone. */
export const zoneIdOf = (s: Selection | null): string | null | undefined =>
  s?.kind === 'zone' ? s.zoneId : undefined;
export const effectIdOf = (s: Selection | null) => (s?.kind === 'effect' ? s.effectId : null);
export const graphNodeIdsOf = (s: Selection | null) => (s?.kind === 'nodes' ? s.nodeIds : NO_IDS);
/** Null unless exactly one node is selected. */
export const graphNodeIdOf = (s: Selection | null) =>
  s?.kind === 'nodes' && s.nodeIds.length === 1 ? (s.nodeIds[0] ?? null) : null;

/** From a group, a clip or a pad. */
export function trackOfSelection(selection: Selection | null, program: Program) {
  switch (selection?.kind) {
    case 'group':
    case 'cell':
      return program.tracks.find((track) => track.groupId === selection.groupId);
    case 'clip':
    case 'emptyPad':
      return program.tracks.find((track) => track.id === selection.trackId);
    default:
      return undefined;
  }
}
