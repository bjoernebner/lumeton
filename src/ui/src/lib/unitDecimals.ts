/** A fixed number of decimals per unit, so the width does not change during a drag. */
const UNIT_DECIMALS: Readonly<Record<string, number>> = {
  m: 2,
  '%': 0,
  '°': 0,
  bpm: 1,
  ms: 0,
};

/** `places` applies to units without a fixed number. */
export function unitDecimals(unit: string | undefined, places: number): number {
  return unit === undefined ? places : (UNIT_DECIMALS[unit] ?? places);
}

/** `112.0` for bpm. */
export function unitFigure(value: number, unit: string): string {
  return value.toFixed(unitDecimals(unit, 0));
}
