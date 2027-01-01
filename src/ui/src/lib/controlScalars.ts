/** The ranges of values a control can set. They come from the engine's catalog. */

import type { Catalog, ValueRanges } from '../protocol/wireTypes';

type ControlScalarDomain = 'percent' | 'integer';

export interface ControlScalarRange {
  domain: ControlScalarDomain;
  min: number;
  max: number;
  /** `ms`, for example; null if the number needs none. */
  unit: string | null;
}

export function controlScalarRange(catalog: Catalog, kind: keyof ValueRanges): ControlScalarRange {
  const range = catalog.valueRanges[kind];
  return {
    domain: range.integral ? 'integer' : 'percent',
    min: range.min,
    max: range.max,
    unit: range.unit,
  };
}

/** With its unit, if it has one. */
export function wholeNumberText(
  range: ControlScalarRange,
  value: number,
): { figure: string; unit: string | undefined } {
  return { figure: String(Math.round(value)), unit: range.unit ?? undefined };
}

/** A step in milliseconds, as a share of the current value. */
const MILLISECONDS_DETENT_SHARE = 0.01;

/**
 * `value` after `steps` steps, limited to `range`. Milliseconds change by about 1 % per step, at least 1, so
 * long and short times are equally easy to set.
 */
export function turnedWholeNumber(
  kind: keyof ValueRanges,
  range: ControlScalarRange,
  value: number,
  steps: number,
): number {
  let turned = Math.round(value);
  if (kind === 'milliseconds') {
    for (let left = Math.abs(steps); left > 0; left -= 1) {
      const detent = Math.max(1, Math.round(turned * MILLISECONDS_DETENT_SHARE));
      turned = Math.min(range.max, Math.max(range.min, turned + Math.sign(steps) * detent));
    }
    return turned;
  }
  return Math.min(range.max, Math.max(range.min, turned + steps));
}

/** Maps 0 to 1 onto the range. */
export function mapUnitToControlRange(unit: number, range: ControlScalarRange): number {
  const t = Math.min(1, Math.max(0, unit));
  const value = range.min + (range.max - range.min) * t;
  return range.domain === 'integer' ? Math.round(value) : value;
}
