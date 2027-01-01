import type { MotionShares } from './readUnits';

/** Straight down in real degrees, along the body axis on a head. */
export const MOTION_HOME: MotionShares = { pan: 0.5, tilt: 0.5 };

/** 0 to 1 is -180 to +180 degrees. */
export function panDegrees(pan: number): number {
  return (pan - 0.5) * 360;
}

/** 0 to 1 is -180 to +180 degrees, so it reaches straight up both ways. */
export function tiltDegrees(tilt: number): number {
  return (tilt - 0.5) * 360;
}
