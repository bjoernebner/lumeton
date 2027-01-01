/** Sizes of the mixer in px. Must match its CSS. */

/** The line that is dragged to switch between full and compact. */
const MIXER_EDGE_H = 1;
const MIXER_HEAD_H = 26;
/** A knob with its legend and the gap above. */
const MIXER_PLACE_H = 58;
/** The long fader below the knobs. */
const MIXER_FADER_PLACE_H = 190;
/** Both lines of a compact strip. */
const MIXER_COMPACT_LINES_H = 71;

export const MIXER_FULL_H = MIXER_EDGE_H + MIXER_HEAD_H + 2 * MIXER_PLACE_H + MIXER_FADER_PLACE_H;
export const MIXER_COMPACT_H = MIXER_EDGE_H + MIXER_HEAD_H + MIXER_COMPACT_LINES_H;

export const mixerHeight = (full: boolean) => (full ? MIXER_FULL_H : MIXER_COMPACT_H);
