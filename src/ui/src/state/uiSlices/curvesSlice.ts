import type { UiSlice, UiState } from '../uiStore';

export interface CurveSpot {
  trackId: string;
  clipId: string;
  laneId: string;
}

/** `zoom` 1 shows the whole clip; the beat is the one at the left edge. */
interface CurveView {
  zoom: number;
  firstBeat: number;
}

export interface CurvesSlice {
  /** The chosen lane by clip id. A clip without one shows its first curve (`shownCurve`). */
  chosenLaneIds: Readonly<Record<string, string>>;
  /** By clip id. A clip without an entry shows as a whole. */
  curveViews: Readonly<Record<string, CurveView>>;
  /** By index, because two keys may share a beat. Edits that change the indexes select again. */
  selectedKeys: (CurveSpot & { indexes: readonly number[] }) | null;
  /** The target for Ctrl+V, in beats from the start of the clip. */
  pasteMark: (CurveSpot & { clipBeat: number }) | null;

  chooseLane: (clipId: string, laneId: string) => void;
  setCurveView: (clipId: string, view: CurveView) => void;
  /** Clears the paste mark. Null clears the selection. */
  selectKeys: (keys: CurvesSlice['selectedKeys']) => void;
  /** Clears the selected keys. */
  setPasteMark: (mark: CurvesSlice['pasteMark']) => void;
}

/** The edit keys act on what was selected last, so every other selection clears the keys. */
export const NO_KEYS = { selectedKeys: null, pasteMark: null } as const satisfies Partial<UiState>;

export const createCurvesSlice: UiSlice<CurvesSlice> = (set) => ({
  chosenLaneIds: {},
  curveViews: {},
  ...NO_KEYS,

  chooseLane: (clipId, laneId) =>
    set((s) =>
      s.chosenLaneIds[clipId] === laneId
        ? s
        : { chosenLaneIds: { ...s.chosenLaneIds, [clipId]: laneId } },
    ),
  setCurveView: (clipId, view) => set((s) => ({ curveViews: { ...s.curveViews, [clipId]: view } })),
  selectKeys: (keys) =>
    set({ ...NO_KEYS, selectedKeys: keys && keys.indexes.length > 0 ? keys : null }),
  setPasteMark: (mark) => set({ ...NO_KEYS, pasteMark: mark }),
});
