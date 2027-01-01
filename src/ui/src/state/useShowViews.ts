import { useCallback, useMemo } from 'react';
import { useShallow } from 'zustand/react/shallow';
import { deleteBlockedReason } from '../show/deletability';
import type { StageFixtures } from '../show/fixtureDisplay';
import { type GoboPictures, goboPicturesOf } from '../show/fixtureDrawing';
import {
  activeProgram,
  activeStage,
  allGroups,
  effectOrFirst,
  fixtureTypeOrFirst,
  groupOrFirst,
} from '../show/showLookup';
import type {
  Effect,
  FixtureType,
  Group,
  Program,
  SourceFileState,
  Stage,
} from '../protocol/wireTypes';
import { tempoMapOf, type TempoMap } from '../show/tempoMap';
import { useEngineStore, useLiveStore } from './connectedStores';
import { openLibraryEffectOf, openLibraryFixtureTypeOf, openLibraryStageOf } from './engineStore';
import { shownSelection, type Selection } from './selection';
import { useUiStore } from './uiStore';
import { stageModeOf } from './uiLayout';

/** Views derived from the show, computed only when their source changes. */

export function useActiveProgram(): Program {
  return useEngineStore((s) => activeProgram(s.show, s.session));
}

export function useActiveTempoMap(): TempoMap {
  const program = useActiveProgram();
  const maps = useEngineStore((s) => s.tempoMaps);
  return useMemo(() => tempoMapOf(maps, program), [maps, program]);
}

/** In the order of the tracks, with the Scene groups last. Keeps its reference while nothing changes. */
export function useAllGroups(): readonly Group[] {
  const groups = useEngineStore((s) => s.show.groups);
  const sceneGroups = useEngineStore((s) => s.show.sceneGroups);
  return useMemo(() => allGroups({ groups, sceneGroups }), [groups, sceneGroups]);
}

export function useActiveStage(): Stage {
  return useEngineStore((s) => activeStage(s.show, s.session));
}

export function useStageFixtures(): StageFixtures {
  const { fixtures, fixtureTypes } = useActiveStage();
  return useMemo(() => ({ fixtures, fixtureTypes }), [fixtures, fixtureTypes]);
}

/** For menus that list many objects. */
export function useDeleteBlockedReason(): (id: string) => string | null {
  // Reads only what it needs, so menus do not render again on every edit.
  const removalBlocks = useEngineStore((s) => s.removalBlocks);
  const activeProgramId = useEngineStore((s) => s.session.activeProgramId);
  const activeStageId = useEngineStore((s) => s.session.activeStageId);
  const groups = useEngineStore((s) => s.show.groups);
  const playing = useLiveStore((s) => s.playing);
  return useCallback(
    (id: string) =>
      deleteBlockedReason(
        { removalBlocks, session: { activeProgramId, activeStageId }, show: { groups } },
        playing,
        id,
      ),
    [removalBlocks, activeProgramId, activeStageId, groups, playing],
  );
}

/** Undefined only in a show without effects. */
export function useOpenEffect(): Effect | undefined {
  const openEffectId = useUiStore((s) => s.openEffectId);
  return useEngineStore((s) => effectOrFirst(s.show, openEffectId));
}

/** Undefined while the graph shows an effect of the show. */
export function useOpenLibraryEffect(): Effect | undefined {
  const openLibraryEffectId = useUiStore((s) => s.openLibraryEffectId);
  return useEngineStore((s) => openLibraryEffectOf(s, openLibraryEffectId));
}

/** Undefined for a stage without types. */
export function useOpenFixtureType(): FixtureType | undefined {
  const openFixtureTypeId = useUiStore((s) => s.openFixtureTypeId);
  return useEngineStore((s) =>
    fixtureTypeOrFirst(activeStage(s.show, s.session), openFixtureTypeId),
  );
}

/** Undefined while `patch › type` shows a type of the stage. */
export function useOpenLibraryFixtureType(): FixtureType | undefined {
  const openLibraryFixtureTypeId = useUiStore((s) => s.openLibraryFixtureTypeId);
  return useEngineStore((s) => openLibraryFixtureTypeOf(s, openLibraryFixtureTypeId));
}

/** Of a type of the stage or the library. */
export function useGoboPictures(fixtureType: FixtureType): GoboPictures {
  return useEngineStore((s) => {
    const read = s.libraryFixtureType;
    return read?.fixtureType.id === fixtureType.id
      ? (read.sourceFile?.goboImages ?? read.factoryGobos)
      : goboPicturesOf(fixtureType, s.sourceFiles, s.factoryGobos);
  });
}

/** Of a type of the stage or the library. Undefined for a type that was not imported. */
export function useSourceFile(fixtureType: FixtureType): SourceFileState | undefined {
  return useEngineStore((s) => {
    const read = s.libraryFixtureType;
    if (read?.fixtureType.id === fixtureType.id) return read.sourceFile ?? undefined;
    return s.sourceFiles.find((file) => file.fileHash === fixtureType.source?.fileHash);
  });
}

/** Undefined while `patch` shows the active stage. */
export function useOpenLibraryStage(): Stage | undefined {
  const openLibraryStageId = useUiStore((s) => s.openLibraryStageId);
  return useEngineStore((s) => openLibraryStageOf(s, openLibraryStageId));
}

/** Undefined only in a show without groups. */
export function useOpenGroup(): Group | undefined {
  const openGroupId = useUiStore((s) => s.openGroupId);
  return useEngineStore((s) => groupOrFirst(s.show, openGroupId));
}

/** Without what the show does not have. */
export function useSelection(): Selection | null {
  const workspace = useUiStore((s) => s.workspace);
  const stageMode = useUiStore(stageModeOf);
  const stored = useUiStore((s) => (s.workspace === 'settings' ? null : s.selections[s.workspace]));
  return useEngineStore(
    useShallow((s) =>
      workspace === 'settings' ? null : shownSelection(stored, workspace, stageMode, s),
    ),
  );
}
