import { movedIds } from '../../lib/libraryTrees';
import type { MovedLibraryEntry } from '../../protocol/wireTypes';
import type { TypeNode } from '../../show/typeTree';
import { connectedStores } from '../connectedStores';
import { landing, shownInAnotherWindow } from '../otherWindows';
import { selectionsAfter, selectionsWithIds, shownSelection, type Selection } from '../selection';
import { stageModeOf, type PatchMode, type SelectingWorkspace, type Workspace } from '../uiLayout';
import type { UiSlice, UiState } from '../uiStore';
import { NO_KEYS } from './curvesSlice';
import { trackWindowShowing } from './programSlice';
import { openGroupChange } from './stageSlice';

/**
 * The open objects and the selections. The active program and stage belong to the engine. Read them through
 * `state/useShowViews.ts` or `selectionNow`, which leave out what the show does not have.
 */
export interface SelectionSlice {
  /** The first effect counts if this one does not exist. */
  openEffectId: string | null;
  /** Shown read-only instead of the open effect (`engineStore.libraryEffect`), or null. */
  openLibraryEffectId: string | null;
  /** The first type counts if this one does not exist. */
  openFixtureTypeId: string | null;
  /** Shown read-only instead of the open type (`engineStore.libraryFixtureType`), or null. */
  openLibraryFixtureTypeId: string | null;
  /**
   * Shown read-only instead of the active stage (`engineStore.libraryStage`), or null. Selecting anything in
   * `patch` closes it.
   */
  openLibraryStageId: string | null;
  /** The first group counts if this one does not exist. */
  openGroupId: string | null;
  /** As they were made, see state/selection.ts. */
  selections: Readonly<Record<SelectingWorkspace, Selection | null>>;
  /**
   * The capability that the FX Chain of `monitor` explains. It stays when the selection changes elsewhere.
   */
  liveInstance: { readonly fixtureId: string; readonly instanceId: string } | null;

  setWorkspace: (workspace: Workspace) => void;
  /** The selection stays; see `shownInStageMode`. */
  setPatchMode: (mode: PatchMode) => void;
  /** For a jump to another workspace. If another window shows it already, this one stays. */
  goTo: (workspace: SelectingWorkspace, patchMode?: PatchMode) => void;
  /**
   * Selects one thing, or nothing with null. Clears the selected curve keys. In Perform it also moves the
   * track window to show the track. Never changes the field.
   */
  select: (selection: Selection | null, workspace?: SelectingWorkspace) => void;
  /**
   * Leaves `patch › type`. In `monitor` it also sets what the FX Chain explains. `partId` is the part that
   * was clicked, if the capability only stands for it.
   */
  selectFixture: (fixtureId: string, instanceId?: string | null, partId?: string | null) => void;
  selectInFixtureType: (fixtureTypeId: string, inside: TypeNode) => void;
  showInFxChain: (fixtureId: string, instanceId: string) => void;
  /** In Arrange, or in Perform if that is shown. */
  showTrack: (groupId: string) => void;
  openGroup: (groupId: string) => void;
  openEffect: (effectId: string) => void;
  /** Read-only, after the engine has sent it. */
  openLibraryEffect: (effectId: string) => void;
  openFixtureType: (fixtureTypeId: string) => void;
  /** Read-only, after the engine has sent it. */
  openLibraryFixtureType: (fixtureTypeId: string) => void;
  /** Read-only, after the engine has sent it. */
  openLibraryStage: (stageId: string) => void;
  /** What is selected or open stays so when its entry was renamed or moved, which gives it another id. */
  followMovedLibraryEntries: (moved: readonly MovedLibraryEntry[]) => void;
}

export const createSelectionSlice: UiSlice<SelectionSlice> = (set, get) => ({
  openEffectId: null,
  openLibraryEffectId: null,
  openFixtureTypeId: null,
  openLibraryFixtureTypeId: null,
  openLibraryStageId: null,
  openGroupId: null,
  selections: {
    arrange: null,
    perform: null,
    monitor: null,
    effect: null,
    patch: null,
    assign: null,
  },
  liveInstance: null,

  setWorkspace: (workspace) => set({ workspace, ...NO_KEYS }),
  setPatchMode: (mode) => set({ patchMode: mode }),
  goTo: (workspace, patchMode) => set({ ...landing(workspace, patchMode), ...NO_KEYS }),

  select: (selection, workspace) =>
    set((s) => {
      const into = workspace ?? s.workspace;
      if (into === 'settings') return {};
      return {
        selections: selectionsAfter(s.selections, into, selection),
        ...placeOfSelection(s, selection),
        // A selection in `patch` belongs to the active stage, so that shows again.
        ...(into === 'patch' && selection ? { openLibraryStageId: null } : {}),
        trackWindowStart: trackWindowShowing(s, selection),
        ...NO_KEYS,
      };
    }),
  selectFixture: (fixtureId, instanceId = null, partId = null) => {
    const stageMode = stageModeOf(get());
    if (stageMode === 'type') set({ patchMode: 'patch' });
    if (stageMode === 'monitor' && instanceId !== null)
      set({ liveInstance: { fixtureId, instanceId } });
    get().select({ kind: 'fixture', fixtureId, instanceId, partId });
  },
  selectInFixtureType: (fixtureTypeId, inside) =>
    get().select({ kind: 'fixtureType', fixtureTypeId, inside }),

  showInFxChain: (fixtureId, instanceId) =>
    set((s) => ({
      ...landing('monitor'),
      selections: selectionsAfter(s.selections, 'monitor', {
        kind: 'fixture',
        fixtureId,
        instanceId,
        partId: null,
      }),
      liveInstance: { fixtureId, instanceId },
      ...NO_KEYS,
    })),
  // A window in Perform stays there.
  showTrack: (groupId) => {
    const { workspace } = get();
    if (workspace !== 'perform' && !shownInAnotherWindow('perform')) set(landing('arrange'));
    get().select({ kind: 'group', groupId }, workspace === 'perform' ? 'perform' : 'arrange');
  },
  openGroup: (groupId) => {
    set(landing('assign'));
    get().select({ kind: 'group', groupId }, 'assign');
  },
  openEffect: (effectId) =>
    set((s) => ({ ...effectOpening(s), openEffectId: effectId, openLibraryEffectId: null })),
  openLibraryEffect: (effectId) =>
    set((s) => ({ ...effectOpening(s), openLibraryEffectId: effectId })),
  openFixtureType: (fixtureTypeId) =>
    set((s) => ({
      ...fixtureTypeOpening(s),
      openFixtureTypeId: fixtureTypeId,
      openLibraryFixtureTypeId: null,
    })),
  openLibraryFixtureType: (fixtureTypeId) =>
    set((s) => ({ ...fixtureTypeOpening(s), openLibraryFixtureTypeId: fixtureTypeId })),
  // Nothing of the active stage stays selected.
  openLibraryStage: (stageId) =>
    set((s) => ({
      ...landing('patch', 'patch'),
      openLibraryStageId: stageId,
      selections: selectionsAfter(s.selections, 'patch', null),
      docks: { ...s.docks, inspector: true },
      ...NO_KEYS,
    })),
  followMovedLibraryEntries: (moved) => {
    if (moved.length === 0) return;
    const idNow = movedIds(moved);
    const orNull = (id: string | null) => id && idNow(id);
    set((s) => ({
      selections: selectionsWithIds(s.selections, idNow),
      openLibraryEffectId: orNull(s.openLibraryEffectId),
      openLibraryFixtureTypeId: orNull(s.openLibraryFixtureTypeId),
      openLibraryStageId: orNull(s.openLibraryStageId),
      pickedLibraryEntryId: orNull(s.pickedLibraryEntryId),
      hoveredEffect:
        s.hoveredEffect && 'library' in s.hoveredEffect
          ? { library: idNow(s.hoveredEffect.library) }
          : s.hoveredEffect,
    }));
  },
});

/** Clears the selection of another effect. */
const effectOpening = (s: UiState): Partial<UiState> => ({
  ...landing('effect'),
  selections: selectionsAfter(s.selections, 'effect', null),
  ...NO_KEYS,
});

/** Clears the selection of another type but keeps a fixture in `patch`. Opens the Inspector. */
const fixtureTypeOpening = (s: UiState): Partial<UiState> => ({
  ...landing('patch', 'type'),
  openLibraryStageId: null,
  selections:
    s.selections.patch?.kind === 'fixtureType'
      ? selectionsAfter(s.selections, 'patch', null)
      : s.selections,
  docks: { ...s.docks, inspector: true },
  ...NO_KEYS,
});

/** Selecting a group, an effect or a fixture type also opens it and closes a library one. */
function placeOfSelection(s: UiState, selection: Selection | null): Partial<UiState> {
  switch (selection?.kind) {
    case 'group':
    case 'cell':
    case 'scene':
      return openGroupChange(s, selection.groupId);
    case 'effect':
      return { openEffectId: selection.effectId, openLibraryEffectId: null };
    case 'libraryEffect':
      return { openLibraryEffectId: selection.effectId };
    case 'fixtureType':
      // A selection inside the open library type keeps it open.
      return selection.fixtureTypeId === s.openLibraryFixtureTypeId
        ? {}
        : { openFixtureTypeId: selection.fixtureTypeId, openLibraryFixtureTypeId: null };
    default:
      return {};
  }
}

export function selectionShownBy(s: UiState): Selection | null {
  const published = connectedStores()?.engine.getState();
  if (s.workspace === 'settings' || !published) return null;
  return shownSelection(s.selections[s.workspace], s.workspace, stageModeOf(s), published);
}
