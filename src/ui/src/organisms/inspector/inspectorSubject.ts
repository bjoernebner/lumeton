import type {
  CapabilityInstance,
  Clip,
  Effect,
  Fixture,
  FixtureType,
  Group,
  Scene,
  Show,
  Program,
  Stage,
  Track,
} from '../../protocol/wireTypes';
import {
  activeProgram,
  activeStage,
  effectOrFirst,
  fixtureTypeOrFirst,
  groupById,
  groupOfTrack,
  groupOrFirst,
} from '../../show/showLookup';
import { fixtureTypeOf } from '../../show/fixtureDisplay';
import { isSceneGroup } from '../../show/groupTypes';
import { ALL_ZONE_NAME } from '../../show/zones';
import type { Picked } from '../../show/lampPick';
import { trackClips } from '../../show/trackClips';
import type { TypeNode } from '../../show/typeTree';
import {
  openLibraryEffectOf,
  openLibraryFixtureTypeOf,
  openLibraryStageOf,
  type EngineState,
} from '../../state/engineStore';
import type { Selection } from '../../state/selection';
import type { StageMode } from '../../state/uiLayout';
import type { UiState } from '../../state/uiStore';

/** What the Inspector shows, with its objects from the show. */
export type InspectorSubject =
  /** Without `nodeIds` it is the effect itself. `fromLibrary` means read-only. */
  | {
      readonly kind: 'effect';
      readonly effect: Effect;
      readonly nodeIds: readonly string[];
      readonly fromLibrary: boolean;
    }
  /** `fromLibrary` means read-only. */
  | {
      readonly kind: 'fixtureType';
      readonly fixtureType: FixtureType;
      readonly inside: TypeNode | null;
      readonly fromLibrary: boolean;
    }
  /** `zoneId` is null for `All`. */
  | { readonly kind: 'zone'; readonly zoneId: string | null; readonly name: string }
  | { readonly kind: 'group'; readonly group: Group }
  | { readonly kind: 'clip'; readonly track: Track; readonly group: Group; readonly clip: Clip }
  | {
      readonly kind: 'fixture';
      readonly fixture: Fixture;
      readonly fixtureTypes: readonly FixtureType[];
    }
  | {
      readonly kind: 'capability';
      readonly fixture: Fixture;
      readonly fixtureType: FixtureType;
      readonly capability: CapabilityInstance;
    }
  /** Anything but a single whole fixture. */
  | {
      readonly kind: 'lamps';
      readonly picks: readonly Picked[];
      readonly stage: Stage;
    }
  | { readonly kind: 'audio'; readonly program: Program }
  /** `fromLibrary` means read-only. */
  | {
      readonly kind: 'stage';
      readonly id: string;
      readonly name: string;
      readonly fromLibrary: boolean;
    }
  | { readonly kind: 'scene'; readonly group: Group; readonly scene: Scene };

const NO_NODES: readonly string[] = [];

type Places = Pick<
  UiState,
  | 'workspace'
  | 'openEffectId'
  | 'openLibraryEffectId'
  | 'openFixtureTypeId'
  | 'openLibraryFixtureTypeId'
  | 'openLibraryStageId'
  | 'openGroupId'
> & {
  /** Null for a workspace without a stage. */
  readonly stageMode: StageMode | null;
};

type Published = Pick<
  EngineState,
  'show' | 'session' | 'libraryEffect' | 'libraryFixtureType' | 'libraryStage'
>;

/**
 * The selected object, or else the open one of the workspace. Null if there is neither. Only one level deep,
 * so `useShallow` keeps it during edits elsewhere.
 */
export function inspectorSubject(
  published: Published,
  selection: Selection | null,
  places: Places,
): InspectorSubject | null {
  const libraryStage =
    places.stageMode === 'patch'
      ? openLibraryStageOf(published, places.openLibraryStageId)
      : undefined;
  if (libraryStage) {
    return { kind: 'stage', id: libraryStage.id, name: libraryStage.name, fromLibrary: true };
  }
  return selectedSubject(published, selection) ?? placeSubject(published, places);
}

function placeSubject(
  published: Published,
  {
    workspace,
    stageMode,
    openEffectId,
    openLibraryEffectId,
    openFixtureTypeId,
    openLibraryFixtureTypeId,
    openGroupId,
  }: Places,
): InspectorSubject | null {
  const { show, session } = published;
  if (workspace === 'effect') {
    const fromLibrary = openLibraryEffectOf(published, openLibraryEffectId);
    const effect = fromLibrary ?? effectOrFirst(show, openEffectId);
    return effect
      ? { kind: 'effect', effect, nodeIds: NO_NODES, fromLibrary: fromLibrary !== undefined }
      : null;
  }
  const stage = activeStage(show, session);
  if (stageMode === null) return null;
  const stageSubject: InspectorSubject = {
    kind: 'stage',
    id: stage.id,
    name: stage.name,
    fromLibrary: false,
  };
  if (stageMode === 'assign') {
    const group = groupOrFirst(show, openGroupId);
    return group ? { kind: 'group', group } : stageSubject;
  }
  if (stageMode === 'type') {
    const fromLibrary = openLibraryFixtureTypeOf(published, openLibraryFixtureTypeId);
    const fixtureType = fromLibrary ?? fixtureTypeOrFirst(stage, openFixtureTypeId);
    return fixtureType
      ? { kind: 'fixtureType', fixtureType, inside: null, fromLibrary: fromLibrary !== undefined }
      : stageSubject;
  }
  return stageSubject;
}

function selectedSubject(
  { show, session, libraryEffect, libraryFixtureType }: Published,
  selection: Selection | null,
): InspectorSubject | null {
  const stage = activeStage(show, session);
  switch (selection?.kind) {
    case 'nodes': {
      const { effectId, nodeIds } = selection;
      const effect = show.effects.find((item) => item.id === effectId);
      if (effect) return { kind: 'effect', effect, nodeIds, fromLibrary: false };
      return libraryEffect?.id === effectId
        ? { kind: 'effect', effect: libraryEffect, nodeIds, fromLibrary: true }
        : null;
    }
    case 'effect': {
      const effect = show.effects.find((item) => item.id === selection.effectId);
      return effect ? { kind: 'effect', effect, nodeIds: NO_NODES, fromLibrary: false } : null;
    }
    case 'libraryEffect':
      return libraryEffect?.id === selection.effectId
        ? { kind: 'effect', effect: libraryEffect, nodeIds: NO_NODES, fromLibrary: true }
        : null;
    case 'fixtureType': {
      const { fixtureTypeId, inside } = selection;
      const fixtureType = stage.fixtureTypes.find((item) => item.id === fixtureTypeId);
      if (fixtureType) return { kind: 'fixtureType', fixtureType, inside, fromLibrary: false };
      const read = libraryFixtureType?.fixtureType;
      return read?.id === fixtureTypeId
        ? { kind: 'fixtureType', fixtureType: read, inside, fromLibrary: true }
        : null;
    }
    case 'group':
    case 'cell': {
      const group = groupById(show, selection.groupId);
      return group ? { kind: 'group', group } : null;
    }
    case 'scene': {
      const group = groupById(show, selection.groupId);
      const scene =
        group && isSceneGroup(group)
          ? group.content.scenes.find((item) => item.id === selection.sceneId)
          : undefined;
      return group && scene ? { kind: 'scene', group, scene } : null;
    }
    case 'zone': {
      const { zoneId } = selection;
      if (zoneId === null) return { kind: 'zone', zoneId, name: ALL_ZONE_NAME };
      const zone = show.zones.find((item) => item.id === zoneId);
      return zone ? { kind: 'zone', zoneId, name: zone.name } : null;
    }
    case 'clip':
      return clipSubject(show, activeProgram(show, session), selection.trackId, selection.clipId);
    case 'fixture': {
      const fixture = stage.fixtures.find((item) => item.id === selection.fixtureId);
      if (!fixture) return null;
      const fixtureType = fixtureTypeOf(stage.fixtureTypes, fixture);
      const capability = fixture.capabilityInstances.find(
        (item) => item.id === selection.instanceId,
      );
      return fixtureType && capability
        ? { kind: 'capability', fixture, fixtureType, capability }
        : { kind: 'fixture', fixture, fixtureTypes: stage.fixtureTypes };
    }
    case 'lamps':
      return { kind: 'lamps', picks: selection.picks, stage };
    case 'audio': {
      const program = activeProgram(show, session);
      return program.id === selection.programId ? { kind: 'audio', program } : null;
    }
    case 'stage':
      return { kind: 'stage', id: stage.id, name: stage.name, fromLibrary: false };
    default:
      // An empty pad has nothing to show, and a marker is edited in the time strip.
      return null;
  }
}

function clipSubject(
  show: Show,
  program: Program,
  trackId: string,
  clipId: string,
): InspectorSubject | null {
  const track = program.tracks.find((item) => item.id === trackId);
  const group = groupOfTrack(show, track);
  const clip = track && trackClips(track).find((item) => item.id === clipId);
  return track && group && clip ? { kind: 'clip', track, group, clip } : null;
}
