import type { ControlScalarRange } from './controlScalars';

/**
 * The share of a value between `min` and `max`. Milliseconds use a log scale, so short and long times both
 * have room.
 */
export function scaleShare(value: number, range: ControlScalarRange, log: boolean): number {
  const span = Math.max(1e-6, range.max - range.min);
  if (!log) return (value - range.min) / span;
  return Math.log1p(Math.max(0, value - range.min)) / Math.log1p(Math.max(1, span));
}

/** The inverse of `scaleShare`, in whole ms on a log scale. */
export function valueOfScaleShare(share: number, range: ControlScalarRange, log: boolean): number {
  const span = Math.max(1e-6, range.max - range.min);
  if (!log) return range.min + share * span;
  return Math.round(range.min + Math.expm1(share * Math.log1p(Math.max(1, span))));
}
