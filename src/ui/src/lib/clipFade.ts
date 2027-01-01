import type { Clip } from '../protocol/wireTypes';
import { snapToGrid } from './grid';

/** In beats; the engine checks the same grid. */
const FADE_GRID = 0.25;

/** Must match the stylesheet. */
export const FADE_GRIP_PX = 8;

export type FadeSide = 'fadeIn' | 'fadeOut';

/** The clip after one fade was dragged by `delta` beats. The fades never overlap. */
export function draggedFade<T extends Pick<Clip, 'length' | 'fadeIn' | 'fadeOut'>>(
  stored: T,
  side: FadeSide,
  delta: number,
): T {
  if (side === 'fadeIn') {
    const fadeIn = snapToGrid(stored.fadeIn + delta, FADE_GRID);
    return { ...stored, fadeIn: Math.min(stored.length - stored.fadeOut, Math.max(0, fadeIn)) };
  }
  const fadeOut = snapToGrid(stored.fadeOut - delta, FADE_GRID);
  return { ...stored, fadeOut: Math.min(stored.length - stored.fadeIn, Math.max(0, fadeOut)) };
}

/** Shortens the fades to fit the clip, first the one on `side`. */
export function withFittedFades<T extends Pick<Clip, 'length' | 'fadeIn' | 'fadeOut'>>(
  clip: T,
  side: FadeSide,
): T {
  const room = Math.floor(clip.length / FADE_GRID) * FADE_GRID;
  const other: FadeSide = side === 'fadeIn' ? 'fadeOut' : 'fadeIn';
  const kept = Math.min(clip[other], room);
  return { ...clip, [other]: kept, [side]: Math.min(clip[side], room - kept) };
}

/** `fade in 2 beats` */
export function fadeReadout(clip: Pick<Clip, 'fadeIn' | 'fadeOut'>, side: FadeSide): string {
  const beats = clip[side];
  const label = side === 'fadeIn' ? 'fade in' : 'fade out';
  return `${label} ${beats} ${beats === 1 ? 'beat' : 'beats'}`;
}
