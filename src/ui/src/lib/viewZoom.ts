/** The zoom of the graph and the arrangement. */

/** In percent. */
export type ZoomRange = { min: number; max: number };

/** From a long set on one screen to a quarter beat that is easy to grab. */
export const ARRANGEMENT_ZOOM: ZoomRange = { min: 6, max: 800 };
/** The stops of the zoom keys, each about twice the last. */
const ARRANGEMENT_ZOOM_STEPS = [6, 12, 25, 50, 100, 200, 400, 800];
/**
 * A graph zooms out only until its overview cards would touch (`overviewZoomFloor`); a larger one scrolls.
 */
export const GRAPH_ZOOM: ZoomRange = { min: 25, max: 200 };
/** Fit never enlarges. */
export const GRAPH_FIT_MAX_PCT = 100;
const ZOOM_DEFAULT_PCT = 100;
/** At 100 % a 4/4 bar is 36px wide. */
const BASE_BEAT_PX = 9;
/** The grid for dragging nodes, also used by the canvas for its dots (`--graph-snap-px`). */
export const GRAPH_SNAP_PX = 20;

export function snapGraphPos(
  x: number,
  y: number,
  grid: number = GRAPH_SNAP_PX,
): { x: number; y: number } {
  return {
    x: Math.round(x / grid) * grid,
    y: Math.round(y / grid) * grid,
  };
}

export function clampZoomPct(pct: number, range: ZoomRange): number {
  if (!Number.isFinite(pct)) return ZOOM_DEFAULT_PCT;
  return Math.min(range.max, Math.max(range.min, Math.round(pct)));
}

/** The next stop in `direction` (1 in, -1 out). Wheel and scrollbar zoom freely. */
export function steppedArrangementZoomPct(pct: number, direction: 1 | -1): number {
  return direction > 0
    ? (ARRANGEMENT_ZOOM_STEPS.find((step) => step > pct) ?? ARRANGEMENT_ZOOM.max)
    : (ARRANGEMENT_ZOOM_STEPS.findLast((step) => step < pct) ?? ARRANGEMENT_ZOOM.min);
}

/** Neither limited nor rounded. */
export function zoomPctFromBeatPx(beatPx: number): number {
  return (beatPx / BASE_BEAT_PX) * 100;
}

export function beatPxFromZoom(pct: number): number {
  return (BASE_BEAT_PX * clampZoomPct(pct, ARRANGEMENT_ZOOM)) / 100;
}
