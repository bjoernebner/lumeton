import type { CSSProperties, FocusEvent } from 'react';
import { clampWindowStart, lastWindowStart, windowStartShowing } from '../../lib/movingWindow';
import { COLUMN_MIN_W, RIGHT_COLUMN_W, ROW_H, SCROLLBAR_W } from '../../lib/rowGeometry';
import { padsHeight } from './layout';

export type ProgramView = 'arrange' | 'perform';

/** The visible tracks in Perform and in the mixer. */
export interface TrackWindow {
  /** In columns. */
  size: number;
  /** The first visible column. */
  start: number;
  /** The largest `start`. */
  lastStart: number;
  /** The base width in px. Visible columns can be a pixel wider (`columnWidth`). */
  columnW: number;
  /** The width of all visible columns, up to the right column. */
  width: number;
}

/** Without the right column and the vertical scrollbar. */
export const columnsWidth = (viewWidth: number) =>
  Math.max(0, viewWidth - RIGHT_COLUMN_W - SCROLLBAR_W);

/**
 * As many columns as fit at their minimum width, all in whole pixels. The rest of a fraction goes to the
 * scrollbar on the right, so no line blurs.
 */
export function trackWindow(storedStart: number, width: number, trackCount: number): TrackWindow {
  const whole = Math.floor(width);
  const size = Math.max(1, Math.floor(whole / COLUMN_MIN_W));
  const columnW = Math.max(COLUMN_MIN_W, Math.floor(whole / size));
  return {
    size,
    start: clampWindowStart(storedStart, size, trackCount),
    lastStart: lastWindowStart(size, trackCount),
    columnW,
    width: Math.max(whole, size * columnW),
  };
}

/** The pixels left over by the division go to the first columns, one each. */
export function columnWidth(window: TrackWindow, place: number): number {
  const spare = window.width - window.size * window.columnW;
  return window.columnW + (place >= 0 && place < spare ? 1 : 0);
}

/** In px from the left edge of the window. */
function columnLeft(window: TrackWindow, place: number): number {
  let left = 0;
  for (let before = 0; before < place; before++) left += columnWidth(window, before);
  return left;
}

/** For a place without a track. */
export function placeStyle(window: TrackWindow, place: number): CSSProperties {
  const left = { '--place-left': `${columnLeft(window, place)}px` };
  return { width: columnWidth(window, place), ...left };
}

/** In px from the left edge, limited to the visible part. Null if no part is visible. */
export function spanInTrackWindow(
  window: TrackWindow,
  first: number,
  count: number,
): { left: number; width: number } | null {
  const from = Math.max(first, window.start) - window.start;
  const to = Math.min(first + count, window.start + window.size) - window.start;
  if (to <= from) return null;
  const left = columnLeft(window, from);
  let width = 0;
  for (let place = from; place < to; place++) width += columnWidth(window, place);
  return { left, width };
}

/** In rows from the top, limited to the visible part. Null if no part is visible. */
export function spanInPadWindow(
  window: PagedWindow,
  first: number,
  count: number,
): { top: number; rows: number } | null {
  const from = Math.max(first, window.start);
  const to = Math.min(first + count, window.start + window.size);
  return to <= from ? null : { top: from - window.start, rows: to - from };
}

/** The places after the ghost track. */
export function emptyPlaces(columns: TrackWindow, trackCount: number): number[] {
  const first = trackCount + 1 - columns.start;
  return Array.from({ length: Math.max(0, columns.size - first) }, (_, i) => first + i);
}

/** A list that pages by whole places. */
export interface PagedWindow {
  /** The number of visible places. */
  size: number;
  /** The first visible place. */
  start: number;
}

/** Moves the window to a place that gets the focus, because the list cannot scroll by itself. */
export function windowFollowsFocus(window: PagedWindow, setStart: (start: number) => void) {
  return (e: FocusEvent<HTMLElement>) => {
    const place = [...e.currentTarget.children].findIndex((child) => child.contains(e.target));
    if (place < 0) return;
    const start = windowStartShowing(window.start, window.size, place);
    if (start !== window.start) setStart(start);
  };
}

/**
 * The rows that fit between the heads and the create row. At least one if there are any, so a pad stays
 * reachable on a small screen.
 */
export function padWindow(padsH: number, rows: number, storedStart: number): PagedWindow {
  const fit = Math.floor((padsH - padsHeight(0)) / ROW_H);
  const size = Math.min(rows, Math.max(1, fit));
  return { size, start: clampWindowStart(storedStart, size, rows) };
}

/** In px, with the gap for each size. */
export const MINI_GRID_CELL = {
  max: { width: 10, height: 7, gap: 2 },
  min: { width: 6, height: 3, gap: 1 },
} as const;

/**
 * One axis of the mini grid. The cells shrink until all places fit. If the smallest are still too large, only
 * the places around the frame are shown, with a cut cell where more follow.
 */
export interface MiniGridAxis {
  cell: number;
  gap: number;
  /** In px. */
  length: number;
  /** In px; 0 if all places fit. */
  offset: number;
}

/** `count` is at least 1, `room` is in px. The gap is 2px, or 1px for small cells. */
export function miniGridAxis(
  count: number,
  room: number,
  maxCell: number,
  minCell: number,
  frameFirst: number,
  frameCount: number,
): MiniGridAxis {
  const fitting = (gap: number) => Math.min(maxCell, Math.floor((room + gap) / count) - gap);
  const roomy = fitting(MINI_GRID_CELL.max.gap) >= (maxCell + minCell) / 2;
  const gap = roomy ? MINI_GRID_CELL.max.gap : MINI_GRID_CELL.min.gap;
  const cell = Math.max(minCell, fitting(gap));
  const pitch = cell + gap;
  const total = count * pitch - gap;
  if (total <= room) return { cell, gap, length: total, offset: 0 };
  // Less than half, so it is clearly cut.
  const endCut = Math.floor(cell / 2);
  const whole = Math.max(1, Math.floor((room - endCut) / pitch));
  const length = whole * pitch + endCut;
  // In the middle both ends share the space.
  const firstCut = Math.floor((cell + endCut) / 2);
  const offsets = [0, total - length];
  for (let first = 1; first <= count - whole; first++) offsets.push(first * pitch - gap - firstCut);
  const wanted = (frameFirst + frameCount / 2) * pitch - gap / 2 - length / 2;
  const offset = offsets.reduce((best, candidate) =>
    Math.abs(candidate - wanted) < Math.abs(best - wanted) ? candidate : best,
  );
  return { cell, gap, length, offset };
}

/** The start that puts `index` in the middle, limited to the existing places. */
export function windowStartCentering(index: number, size: number, count: number): number {
  return clampWindowStart(index - Math.floor((size - 1) / 2), size, count);
}
