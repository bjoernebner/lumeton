import type { StageOrthoView } from '../../lib/beamDirection';
import { clamp } from '../../lib/clamp';
import type { Stage, UniverseNumber } from '../../protocol/wireTypes';
import { pickTreeOf, type Picked } from '../../show/lampPick';
import { SIDE_LIST_PX, TYPE_TREE_PX, type StageOverlays, type StageView } from '../uiLayout';
import type { UiSlice, UiState } from '../uiStore';

/** The views of the stage, the fixture type and the DMX map, and what is grabbed in `assign`. */
export interface StageSlice {
  /** The same in every workspace with the big stage. */
  stageView: StageView;
  /** The small stage under the Inspector. */
  cornerStageView: StageOrthoView;
  /** In `patch › type`. */
  fixtureTypeView: StageView;
  /** Rows opened (true) or folded (false) by the user; other rows have their default. */
  typeTreeRows: ReadonlyMap<string, boolean>;
  /** If the stage lacks it, the next lower one shows (`shownMapUniverse`). Also used for new fixtures. */
  dmxMapUniverse: UniverseNumber;
  /**
   * Picked in `assign` on the stage or in the fixture list to add to the open group, in the order of the
   * clicks. Not a selection, so the Inspector stays.
   */
  grabbed: readonly Picked[];
  /** Whether rows of the fixture list were clicked one by one. A frame on the stage gives no order. */
  grabbedInOrder: boolean;
  /** Whether a drag carries what is grabbed. */
  carrying: boolean;

  setStageView: (view: StageView) => void;
  setCornerStageView: (view: StageOrthoView) => void;
  setFixtureTypeView: (view: StageView) => void;
  setStageOverlays: (overlays: StageOverlays) => void;
  setSideListPx: (px: number) => void;
  /** Null resets the width. */
  setTypeTreePx: (px: number | null) => void;
  setTypeTreeRow: (rowKey: string, open: boolean) => void;
  setDmxMapUniverse: (universe: UniverseNumber) => void;
  /** Ends a running drag, so Escape cancels it. */
  grab: (picks: readonly Picked[], inOrder?: boolean) => void;
  /** Lets go of what the stage does not have, after a change of the stage or an undo. */
  keepGrabbedOn: (stage: Stage) => void;
  /** Starts a drag with what is grabbed. */
  carry: () => void;
  /** Ends the drag. What is grabbed stays so. */
  endCarry: () => void;
}

export const createStageSlice: UiSlice<StageSlice> = (set) => ({
  stageView: 'perspective',
  cornerStageView: 'front',
  fixtureTypeView: 'perspective',
  typeTreeRows: new Map(),
  dmxMapUniverse: 1,
  grabbed: [],
  grabbedInOrder: false,
  carrying: false,

  setStageView: (view) => set({ stageView: view }),
  setCornerStageView: (view) => set({ cornerStageView: view }),
  setFixtureTypeView: (view) => set({ fixtureTypeView: view }),
  setStageOverlays: (overlays) => set({ stageOverlays: overlays }),
  setSideListPx: (px) =>
    set({ sideListPx: clamp(Math.round(px), SIDE_LIST_PX.min, SIDE_LIST_PX.max) }),
  setTypeTreePx: (px) =>
    set({
      typeTreePx: px === null ? null : clamp(Math.round(px), TYPE_TREE_PX.min, TYPE_TREE_PX.max),
    }),
  setTypeTreeRow: (rowKey, open) =>
    set((s) =>
      s.typeTreeRows.get(rowKey) === open
        ? {}
        : { typeTreeRows: new Map(s.typeTreeRows).set(rowKey, open) },
    ),
  setDmxMapUniverse: (universe) => set({ dmxMapUniverse: universe }),
  grab: (picks, inOrder = false) =>
    set({ grabbed: picks, grabbedInOrder: inOrder, carrying: false }),
  keepGrabbedOn: (stage) =>
    set((s) => {
      if (s.grabbed.length === 0) return {};
      const tree = pickTreeOf(stage);
      const left = s.grabbed.filter((picked) => tree.pathTo(picked).length > 0);
      return left.length === s.grabbed.length ? {} : { grabbed: left, carrying: false };
    }),
  carry: () => set({ carrying: true }),
  endCarry: () => set({ carrying: false }),
});

/** Another group starts with nothing grabbed. */
export const openGroupChange = (s: UiState, openGroupId: string | null): Partial<UiState> =>
  openGroupId === s.openGroupId ? {} : { openGroupId, grabbed: [] };
