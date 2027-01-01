import { curveShareY, curveYShare } from '../../lib/automationPath';
import { scaleShare, valueOfScaleShare } from '../../lib/curveScale';
import { snapToGrid } from '../../lib/grid';
import type { Clip } from '../../protocol/wireTypes';
import { fittedLaneValue, type ClipCurveLane } from '../../show/clipCurves';

export interface Point {
  x: number;
  y: number;
}

/** Converts between beats and values of a lane and points in the drawing. */
export type CurvePlot = ReturnType<typeof curvePlot>;

/**
 * The drawing starts at the start of the clip, which is content beat `offset`. `pad` is the room above and
 * below the range. Milliseconds use a log scale.
 */
export function curvePlot(
  lane: ClipCurveLane,
  clip: Clip,
  { beatPx, height, pad }: { beatPx: number; height: number; pad: number },
) {
  const xOf = (beat: number) => (beat - clip.offset) * beatPx;
  const yOf = (value: number) =>
    curveShareY(scaleShare(value, lane.range, lane.logScale), height, pad);
  /** Snapped to the grid and limited to the clip. */
  const clipBeatAt = (x: number) => Math.min(clip.length, Math.max(0, snapToGrid(x / beatPx)));
  return {
    width: Math.max(1, clip.length * beatPx),
    /** No key goes further back: the start of the content, or of a clip that begins before it. */
    firstBeat: Math.min(0, clip.offset),
    xOf,
    yOf,
    pointOf: (key: { beat: number; value: number }): Point => ({
      x: xOf(key.beat),
      y: yOf(key.value),
    }),
    clipBeatAt,
    /** The content beat and value at a point. */
    keyAt: ({ x, y }: Point) => {
      const share = Math.min(1, Math.max(0, curveYShare(y, height, pad)));
      return {
        beat: clipBeatAt(x) + clip.offset,
        value: fittedLaneValue(lane, valueOfScaleShare(share, lane.range, lane.logScale)),
      };
    },
  };
}

/** Converts window coordinates to pixels of the element. */
export function pointIn(element: Element, e: { clientX: number; clientY: number }): Point {
  const box = element.getBoundingClientRect();
  return { x: e.clientX - box.left, y: e.clientY - box.top };
}
