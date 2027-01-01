/** The finest timeline grid, in beats. */
export const QUARTER_BEAT = 0.25;

/** Closer lines would blur into a grey area. */
const MIN_LINE_PX = 6;

export function snapToGrid(beats: number, grid: number = QUARTER_BEAT): number {
  return Math.round(beats / grid) * grid;
}

/** In beats. A level that is too dense is thinned out. */
export interface TimelineGrid {
  /** The finest line drawn; dragged clips snap to it. */
  finest: number;
  beats: number;
  /** Thinned in powers of two while the bars are too narrow. */
  bars: number;
}

/** The grid follows the zoom, down to a quarter beat. `barBeats` is the bar of one meter. */
export function timelineGrid(beatPx: number, barBeats: number): TimelineGrid {
  let bars = Math.max(QUARTER_BEAT, barBeats);
  while (beatPx > 0 && bars * beatPx < MIN_LINE_PX) bars *= 2;
  const drawn = (beats: number) => beats < bars && beats * beatPx >= MIN_LINE_PX;
  const beats = drawn(1) ? 1 : bars;
  return { finest: drawn(QUARTER_BEAT) ? QUARTER_BEAT : beats, beats, bars };
}

/** By transform, so following the program causes no layout. */
export function beatShift(beat: number, beatPx: number): string {
  return `translateX(${beat * beatPx}px)`;
}
