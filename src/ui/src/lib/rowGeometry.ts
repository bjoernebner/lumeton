/**
 * The row heights of Arrange and Perform. Must match `--ui-row-h`, `--ui-clip-h`, `--ui-clip-gap`,
 * `--ui-row-unfolded-h` and `--ui-top-row-h` in `tokens.css`.
 */

/** A track in Arrange and a pad row in Perform, with the gap below. */
export const ROW_H = 32;
/** A clip in Arrange and a pad in Perform. */
export const CLIP_H = 28;
export const CLIP_GAP = ROW_H - CLIP_H;
/** The height of an unfolded track in rows: the clip and the curves below it. */
export const UNFOLDED_ROWS = { min: 2, standard: 3, max: 12 } as const;

/**
 * The row above the tracks: the time strip in Arrange, the column heads in Perform. The same in both, so
 * nothing moves when the view switches.
 */
export const TOP_ROW_H = 62;
/** The cues and the master in Perform, the track heads and the master in Arrange. */
export const RIGHT_COLUMN_W = 143;
/**
 * Including the 1px line. The columns share the width equally, and another one appears as soon as all of them
 * still have this much.
 */
export const COLUMN_MIN_W = 143;
/** `--ui-scrollbar` in the CSS. */
export const SCROLLBAR_W = 12;
