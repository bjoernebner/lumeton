import type { MotionInvert, MotionMapping } from '../protocol/wireTypes';

export const NO_INVERT: MotionInvert = { pan: false, tilt: false, upDown: false };

/** The switches each motion mapping has; the engine refuses those of the other one. */
export const MOTION_INVERTS: Record<
  MotionMapping,
  readonly { key: keyof MotionInvert; name: string; turns: string }[]
> = {
  realDegrees: [{ key: 'upDown', name: 'up/down', turns: 'up and down' }],
  fullTravel: [
    { key: 'pan', name: 'pan', turns: 'the pan travel' },
    { key: 'tilt', name: 'tilt', turns: 'the tilt travel' },
  ],
};

/** Whether the invert turns anything round; a stage keeps none that does not. */
export function turnsRound(invert: MotionInvert): boolean {
  return invert.pan || invert.tilt || invert.upDown;
}
