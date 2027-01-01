/**
 * The mixer values that are saved with the show. `speed` scales the clock of the effects, `scale` moves the
 * places of the lamps to or from the middle. Their ranges come from the catalog (`catalog.mixerKnobs`).
 */

export type MixerKnob = 'speed' | 'scale';

/** The values that Reset and Reset All set back. */
export type TrackMixerValue = 'blend' | MixerKnob;

const NEUTRAL_BLEND = 1;
export const NEUTRAL_SPEED = 1;
export const NEUTRAL_SCALE = 1;
export const NEUTRAL_HUE = 0;

const NEUTRAL: Readonly<Record<TrackMixerValue, number>> = {
  blend: NEUTRAL_BLEND,
  speed: NEUTRAL_SPEED,
  scale: NEUTRAL_SCALE,
};

export function neutralOf(value: TrackMixerValue): number {
  return NEUTRAL[value];
}

export function knobIsNeutral(knob: TrackMixerValue, value: number): boolean {
  return value === NEUTRAL[knob];
}

/** `1/4x`, `1/2x`, `1x`, `2x` or `4x`. */
export function speedText(speed: number): string {
  return speed < 1 ? `1/${Math.round(1 / speed)}x` : `${speed}x`;
}

export function scaleText(scale: number): string {
  return `${Math.round(scale * 100)}%`;
}

export function levelText(share: number): string {
  return `${Math.round(share * 100)}%`;
}

/** Degrees with their sign, from a fraction of a turn. */
export function hueText(turn: number): string {
  const degrees = Math.round(turn * 360);
  return degrees > 0 ? `+${degrees}°` : `${degrees}°`;
}
