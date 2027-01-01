/**
 * Files and messages hold shares of 1; users read percent and degrees. These functions convert at the edge of
 * the widgets.
 */
const CIRCLE = 360;

/** Removes rounding noise: 0.07 of 100 is 7, not 7.000000000000001. */
const tidy = (read: number) => Number(read.toFixed(6));

/**
 * `level` is 0 to 100 %, `hue` is degrees around the circle, `motion` is percent around the middle,
 * `motionDegrees` is for Motion groups with real degrees, and `temperature` is -100 to 100 % around neutral,
 * shown in words (`temperatureText.ts`).
 */
export type ShareReading = 'level' | 'hue' | 'motion' | 'motionDegrees' | 'temperature';

interface ReadingScale {
  /** What a share of 1 stands for, in the unit. */
  span: number;
  /** The share that reads 0. */
  zero: number;
  unit: '%' | '°';
}

const READING_SCALES: Record<ShareReading, ReadingScale> = {
  level: { span: 100, zero: 0, unit: '%' },
  hue: { span: CIRCLE, zero: 0, unit: '°' },
  motion: { span: 100, zero: 0.5, unit: '%' },
  motionDegrees: { span: CIRCLE, zero: 0.5, unit: '°' },
  temperature: { span: 200, zero: 0.5, unit: '%' },
};

export const percentOfShare = (share: number) => tidy(share * 100);

/** `-36` for a motion of 0.4 in degrees. */
export function readOfShare(reading: ShareReading, share: number): number {
  const { span, zero } = READING_SCALES[reading];
  return tidy((share - zero) * span);
}

/** The inverse of `readOfShare`. */
export function shareOfRead(reading: ShareReading, read: number): number {
  const { span, zero } = READING_SCALES[reading];
  // Nine places are more than the engine holds and drop the rounding noise.
  return Number((read / span + zero).toFixed(9));
}

/** `-180` and `180` for a motion in degrees. */
export function readingEnds(reading: ShareReading): { min: number; max: number } {
  return { min: readOfShare(reading, 0), max: readOfShare(reading, 1) };
}

export const readingUnit = (reading: ShareReading) => READING_SCALES[reading].unit;

/** A motion and a temperature read around their middle, so their numbers have a sign. */
export const isSignedReading = (reading: ShareReading | undefined) =>
  reading !== undefined && READING_SCALES[reading].zero !== 0;

/** `-36`, `+36` or `0`. */
export function signedFigure(read: number): string {
  // Adding 0 turns -0 into 0.
  const whole = Math.round(read) + 0;
  return whole > 0 ? `+${whole}` : String(whole);
}

function readingFigure(reading: ShareReading, share: number): string {
  const read = readOfShare(reading, share);
  return isSignedReading(reading) ? signedFigure(read) : String(Math.round(read) + 0);
}

/** `40%`, `210°`, `-10%` or `-36°`. */
export const readingText = (reading: ShareReading, share: number) =>
  `${readingFigure(reading, share)}${readingUnit(reading)}`;

/** Hue and saturation as shares of 1. */
export interface ColorShares {
  hue: number;
  saturation: number;
}

/** Shares of 1, 0.5 is home. */
export interface MotionShares {
  pan: number;
  tilt: number;
}
