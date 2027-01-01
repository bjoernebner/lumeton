/** Finds a free spot for cards that are dropped, added or pasted. */

import type { GraphCard } from '../../show/effectGraph';
import { GRAPH_SNAP_PX, snapGraphPos } from '../../lib/viewZoom';
import {
  NODE_W,
  OVERVIEW_GAP,
  cardFootprint,
  cardWorldSize,
  estimateNodeHeight,
  pinRows,
  tooClose,
  type Box,
  type GraphZoom,
  type PlacedCard,
  type Point,
} from './nodeEditorGeometry';

/** Covers the full card and the card at this zoom, so it overlaps in neither view. */
export function placementFootprint(card: GraphCard, at: Point, zoom: GraphZoom): Box {
  const drawn = cardWorldSize(card, zoom);
  return cardFootprint(card, at, zoom, {
    w: Math.max(NODE_W, drawn.w),
    h: Math.max(estimateNodeHeight(pinRows(card)), drawn.h),
  });
}

/** One grid step, or in the overview at least `OVERVIEW_GAP`. */
export function placementGap({ pct, overview }: GraphZoom): Point {
  if (!overview) return { x: GRAPH_SNAP_PX, y: GRAPH_SNAP_PX };
  const unscale = 100 / pct;
  return {
    x: Math.max(GRAPH_SNAP_PX, OVERVIEW_GAP.x * unscale),
    y: Math.max(GRAPH_SNAP_PX, OVERVIEW_GAP.y * unscale),
  };
}

/** In grid steps. */
const DROP_SEARCH_STEPS = 40;

/** Nearest first. */
let dropOffsets: Point[] | null = null;
function nearestOffsets(): Point[] {
  if (dropOffsets) return dropOffsets;
  const offsets: Point[] = [];
  for (let j = -DROP_SEARCH_STEPS; j <= DROP_SEARCH_STEPS; j += 1) {
    for (let i = -DROP_SEARCH_STEPS; i <= DROP_SEARCH_STEPS; i += 1) {
      if (i * i + j * j <= DROP_SEARCH_STEPS * DROP_SEARCH_STEPS) offsets.push({ x: i, y: j });
    }
  }
  offsets.sort((a, b) => a.x * a.x + a.y * a.y - (b.x * b.x + b.y * b.y) || a.y - b.y || a.x - b.x);
  dropOffsets = offsets.map(({ x, y }) => ({ x: x * GRAPH_SNAP_PX, y: y * GRAPH_SNAP_PX }));
  return dropOffsets;
}

/**
 * The offset that moves the cards `moving` to the nearest free spot, in grid steps. They move together and
 * stay right of and below `edge`. No resting card moves.
 */
export function dropOffset(
  moving: readonly Box[],
  resting: readonly Box[],
  zoom: GraphZoom,
  edge: Point,
): Point {
  const gap = placementGap(zoom);
  const fits = (offset: Point) =>
    moving.every(
      (box) =>
        box.x + offset.x >= edge.x &&
        box.y + offset.y >= edge.y &&
        resting.every(
          (other) =>
            !tooClose({ ...box, x: box.x + offset.x, y: box.y + offset.y }, other, gap.x, gap.y),
        ),
    );
  const near = nearestOffsets().find(fits);
  if (near) return near;
  // Nothing is free nearby, so to the right of all cards.
  const right = Math.max(edge.x, ...resting.map((box) => box.x + box.w + gap.x));
  const left = Math.min(...moving.map((box) => box.x));
  const top = Math.min(...moving.map((box) => box.y));
  return {
    x: Math.ceil((right - left) / GRAPH_SNAP_PX) * GRAPH_SNAP_PX,
    y: Math.max(0, Math.ceil((edge.y - top) / GRAPH_SNAP_PX) * GRAPH_SNAP_PX),
  };
}

/**
 * Where moved cards land, by card id. The grabbed one snaps to the grid and the others keep their distance to
 * it.
 */
export function landingOf(
  moved: readonly PlacedCard[],
  grabbedId: string,
  delta: Point,
  resting: readonly PlacedCard[],
  zoom: GraphZoom,
  edge: Point,
): Record<string, Point> {
  const grabbed = moved.find(({ card }) => card.id === grabbedId)?.at ?? { x: 0, y: 0 };
  const snapped = snapGraphPos(grabbed.x + delta.x, grabbed.y + delta.y);
  const wished = moved.map(({ card, at }) => ({
    card,
    at: { x: at.x + snapped.x - grabbed.x, y: at.y + snapped.y - grabbed.y },
  }));
  const footprints = (cards: readonly PlacedCard[]) =>
    cards.map(({ card, at }) => placementFootprint(card, at, zoom));
  const offset = dropOffset(footprints(wished), footprints(resting), zoom, edge);
  return Object.fromEntries(
    wished.map(({ card, at }) => [card.id, { x: at.x + offset.x, y: at.y + offset.y }]),
  );
}
