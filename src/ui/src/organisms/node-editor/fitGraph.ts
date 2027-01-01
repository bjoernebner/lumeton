import { GRAPH_FIT_MAX_PCT, clampZoomPct } from '../../lib/viewZoom';
import {
  OUTPUT_ROOM,
  OUTPUT_TOP,
  OVERVIEW_BELOW_PCT,
  cardWorldSize,
  type PlacedCard,
  type Point,
} from './nodeEditorGeometry';

/** In screen px. Larger than `WORLD_PAD`, so a fitted graph has no scrollbars. */
const FIT_MARGIN = 48;

/** At zoom `pct`, because overview cards change their size. */
function boundsAt(cards: readonly PlacedCard[], pct: number) {
  let minX = Infinity;
  let minY = Infinity;
  let maxX = -Infinity;
  let maxY = -Infinity;
  for (const { card, at } of cards) {
    const size = cardWorldSize(card, { pct, overview: pct < OVERVIEW_BELOW_PCT });
    minX = Math.min(minX, at.x);
    minY = Math.min(minY, at.y);
    maxX = Math.max(maxX, at.x + size.w);
    maxY = Math.max(maxY, at.y + size.h);
  }
  return { minX, minY, w: maxX - minX, h: maxY - minY };
}

/**
 * The zoom and origin that show all cards to the left of the Output, or if that is too narrow, below it. A
 * graph that is still too large starts at its top left corner.
 */
export function fitGraph(
  cards: readonly PlacedCard[],
  canvas: { w: number; h: number },
  outputHeight: number,
  minPct: number,
): { pct: number; origin: Point } {
  // An empty graph opens at 100 %.
  if (cards.length === 0) return { pct: GRAPH_FIT_MAX_PCT, origin: { x: 0, y: 0 } };
  const range = { min: Math.min(minPct, GRAPH_FIT_MAX_PCT), max: GRAPH_FIT_MAX_PCT };
  /** Fits the cards into the width up to `right`, from `top` down. */
  const frameIn = (right: number, top: number) => {
    const room = { w: right - 2 * FIT_MARGIN, h: canvas.h - top - FIT_MARGIN };
    const fittingAt = (pct: number) => {
      const bounds = boundsAt(cards, pct);
      return Math.min(room.w / bounds.w, room.h / bounds.h) * 100;
    };
    // Overview cards keep their screen size, so the size of the graph depends on the zoom. A few rounds get
    // close to it.
    let pct = range.max;
    for (let round = 0; round < 6; round++) {
      pct = clampZoomPct(Math.floor(Math.min(fittingAt(pct), range.max)), range);
    }
    // The rounds may end slightly too high.
    while (pct > range.min && fittingAt(pct) < pct) pct -= 1;
    const { minX, minY, w } = boundsAt(cards, pct);
    const scale = pct / 100;
    // Centered, but at least at the margin.
    const left = Math.max(FIT_MARGIN, (right - w * scale) / 2);
    return {
      pct,
      origin: { x: left - minX * scale, y: top - minY * scale },
      reachesPast: left + w * scale > right,
    };
  };
  const beside = frameIn(canvas.w - OUTPUT_ROOM, OUTPUT_TOP);
  return beside.reachesPast ? frameIn(canvas.w, OUTPUT_TOP + outputHeight + OUTPUT_TOP) : beside;
}
