import { TOP_ROW_H } from '../../lib/rowGeometry';

/** Sizes in px. Those shared with Perform are in `rowGeometry`. */

/** The ruler at the top of the time strip. */
export const STRIP_BARS_H = 16;
/** The waveform below the ruler. */
export const STRIP_WAVE_H = TOP_ROW_H - STRIP_BARS_H;
/** From the top of the row to the clip. The gap below it is `CLIP_GAP`. */
export const CLIP_TOP = 2;
