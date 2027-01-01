/** The sizes of the cards and the positions of their sockets. */

import type { GraphCard } from '../../show/effectGraph';
import { GRAPH_ZOOM } from '../../lib/viewZoom';

export const NODE_W = 168;
const NODE_TITLE_H = 26;
const NODE_ROW_H = 22;
const NODE_PAD_TOP = 4;
const NODE_PAD_BOTTOM = 4;
/** Both borders of a card. */
const NODE_EDGES = 2;
/** Free space after the last card, in screen px. */
export const WORLD_PAD = 24;
/** In screen px. */
const OUTPUT_EDGE_GAP = 16;
/** The width of the fixed Output at the right edge, in screen px. `fit` and scrolling keep it free. */
export const OUTPUT_ROOM = NODE_W + OUTPUT_EDGE_GAP;
/** In screen px. */
export const OUTPUT_TOP = 40;
export const NODE_H_FALLBACK = 88;
/** With its gap. Must match `.graph-node-label`. */
const CARD_LABEL_H = 19;

export type Point = { x: number; y: number };
/** In the world or on the canvas. */
export type PlacedCard = { card: GraphCard; at: Point };
export type Box = { x: number; y: number; w: number; h: number };
export type GraphZoom = { pct: number; overview: boolean };

export function estimateNodeHeight(rows: number): number {
  const pins = NODE_PAD_TOP + Math.max(1, rows) * NODE_ROW_H + NODE_PAD_BOTTOM;
  return NODE_TITLE_H + pins + NODE_EDGES;
}

/**
 * Below this zoom the cards are drawn as overview cards, and from `OVERVIEW_UNTIL_PCT` on as full ones. The
 * distance avoids flicker at the limit.
 */
export const OVERVIEW_BELOW_PCT = 88;
export const OVERVIEW_UNTIL_PCT = 92;
const OVERVIEW_SOCKET_STEP = 11;
const OVERVIEW_HEAD_H = 26;
const OVERVIEW_MIN_W = 96;
const OVERVIEW_MAX_W = 150;
/** Between columns, also for new cards. */
export const CARD_GAP_X = 72;
/** One column of `tidyGraph`. */
export const LAYOUT_COLUMN = NODE_W + CARD_GAP_X;
/** In screen px. Wide enough for several wires side by side. */
export const OVERVIEW_GAP = { x: 32, y: 8 };

/** In screen px. The cards get narrower with the zoom, but their text keeps its size. */
export function overviewCardWidth(zoomPct: number): number {
  const room = Math.round((LAYOUT_COLUMN * zoomPct) / 100) - OVERVIEW_GAP.x;
  return Math.max(OVERVIEW_MIN_W, Math.min(OVERVIEW_MAX_W, room));
}

/** In screen px. */
export function overviewCardHeight(card: GraphCard): number {
  const sockets = Math.max(card.inputs.length, card.results.length);
  return Math.max(OVERVIEW_HEAD_H, 8 + sockets * OVERVIEW_SOCKET_STEP);
}

/** In screen px, to the center of the socket. */
export function overviewSocketTop(card: GraphCard, index: number, count: number): number {
  const height = overviewCardHeight(card);
  return (height - count * OVERVIEW_SOCKET_STEP) / 2 + index * OVERVIEW_SOCKET_STEP + 5;
}

/** An overview card keeps its size on the screen, so in the world it grows as the zoom gets smaller. */
export function cardWorldSize(card: GraphCard, zoom: GraphZoom): { w: number; h: number } {
  if (!zoom.overview) return { w: NODE_W, h: estimateNodeHeight(pinRows(card)) };
  const unscale = 100 / zoom.pct;
  return { w: overviewCardWidth(zoom.pct) * unscale, h: overviewCardHeight(card) * unscale };
}

/** Between the rail and canvas position 0. */
const CANVAS_INSET = 40;

export function worldOfCanvas(position: Point): Point {
  return { x: position.x + CANVAS_INSET, y: position.y };
}

export function canvasOfWorld(position: Point): Point {
  return { x: position.x - CANVAS_INSET, y: position.y };
}

/** Results, inputs and settings, one row each. */
export function pinRows(card: GraphCard): number {
  const settings = (card.seed !== undefined ? 1 : 0) + (card.stops ? 1 : 0);
  return card.results.length + card.inputs.length + settings;
}

export const FIRST_SOCKET_TOP = NODE_TITLE_H + NODE_PAD_TOP + NODE_ROW_H / 2;

export type PinDirection = 'in' | 'out';

/** In the world, for a card at `at`. */
export function socketSpot(
  card: GraphCard,
  pin: string,
  direction: PinDirection,
  at: Point,
  zoom: GraphZoom,
): Point {
  const out = direction === 'out';
  const pins = out ? card.results : card.inputs;
  const index = Math.max(
    0,
    pins.findIndex((item) => item.name === pin),
  );
  const x = out ? at.x + cardWorldSize(card, zoom).w : at.x;
  if (zoom.overview) {
    return { x, y: at.y + overviewSocketTop(card, index, pins.length) / (zoom.pct / 100) };
  }
  const row = out ? index : card.results.length + index;
  return { x, y: at.y + NODE_TITLE_H + NODE_PAD_TOP + row * NODE_ROW_H + NODE_ROW_H / 2 };
}

/** The box of the card with its label. `size` is the drawn size. */
export function cardFootprint(
  card: GraphCard,
  at: Point,
  zoom: GraphZoom,
  size = cardWorldSize(card, zoom),
): Box {
  const labelH = zoom.overview ? (CARD_LABEL_H * 100) / zoom.pct : CARD_LABEL_H;
  const label = card.label ? labelH : 0;
  return { x: at.x, y: at.y - label, w: size.w, h: size.h + label };
}

export function tooClose(a: Box, b: Box, gapX: number, gapY: number): boolean {
  return (
    a.x < b.x + b.w + gapX &&
    b.x < a.x + a.w + gapX &&
    a.y < b.y + b.h + gapY &&
    b.y < a.y + a.h + gapY
  );
}

/**
 * The lowest zoom at which overview cards keep `OVERVIEW_GAP`. One pixel of tolerance, because the card width
 * is rounded.
 */
export function overviewZoomFloor(cards: readonly PlacedCard[]): number {
  for (let pct = OVERVIEW_BELOW_PCT - 1; pct >= GRAPH_ZOOM.min; pct -= 1) {
    const unscale = 100 / pct;
    const boxes = cards.map(({ card, at }) => cardFootprint(card, at, { pct, overview: true }));
    const gapX = (OVERVIEW_GAP.x - 1) * unscale;
    const gapY = (OVERVIEW_GAP.y - 1) * unscale;
    const crowded = boxes.some((a, i) =>
      boxes.slice(i + 1).some((b) => tooClose(a, b, gapX, gapY)),
    );
    if (crowded) return pct + 1;
  }
  return GRAPH_ZOOM.min;
}
