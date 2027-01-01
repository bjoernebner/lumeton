import type { Program, TempoMapSegment } from '../protocol/wireTypes';
import { snapToGrid, timelineGrid } from '../lib/grid';
import { beatsPerBar } from '../lib/meter';

/**
 * The tempo map of a program from the engine (`tempoMaps` in the show message). Every conversion between
 * seconds, beats and bars goes through it. Each segment names its own start in all three, so nothing here
 * adds up tempos.
 */
export type TempoMap = readonly [TempoMapSegment, ...TempoMapSegment[]];

/** Must match `TempoMap::bar_at` in the engine. */
export interface MapBar {
  /** From 1. */
  readonly number: number;
  /** In beats. */
  readonly start: number;
  /** In beats. Shorter than the meter if a marker cuts the bar. */
  readonly length: number;
}

/** The engine publishes a map for every program, so a missing one is an error. */
export function tempoMapOf(
  maps: Readonly<Record<string, readonly TempoMapSegment[]>>,
  program: Program,
): TempoMap {
  const [first, ...later] = maps[program.id] ?? [];
  if (!first) throw new Error(`The engine published no tempo map for program ${program.id}.`);
  return [first, ...later];
}

/**
 * The map while the marker at `beat` is dragged, so it does not snap to its own bars. Only valid for bars and
 * beats, not for seconds.
 */
export function mapWithoutSegmentAt(map: TempoMap, beat: number): TempoMap {
  const index = map.findIndex((segment) => segment.beat === beat);
  if (index < 1) return map;
  const next = map.findIndex((segment, at) => at > index && segment.barBeat === segment.beat);
  const [first, ...later] = map.filter((_, at) => at < index || (next !== -1 && at >= next));
  return first ? [first, ...later] : map;
}

/** What holds at `beat` without a marker there. At beat 0 the first segment. */
export function segmentBefore(map: TempoMap, beat: number): TempoMapSegment {
  let before = map[0];
  for (const segment of map) {
    if (segment.beat >= beat) break;
    before = segment;
  }
  return before;
}

/** For a perform clip, which has no place in the program and counts its bars from 1. */
export function startOnly(map: TempoMap): TempoMap {
  return [map[0]];
}

/** In quarter notes. */
export function segmentBarBeats(segment: TempoMapSegment): number {
  return beatsPerBar(segment.meterNumerator, segment.meterDenominator);
}

/** The first segment for beats before the program start. */
function segmentIndexAtBeat(map: TempoMap, beat: number): number {
  let index = 0;
  for (let next = 1; next < map.length; next++) {
    const segment = map[next];
    if (!segment || segment.beat > beat) break;
    index = next;
  }
  return index;
}

export function segmentAtBeat(map: TempoMap, beat: number): TempoMapSegment {
  return map[segmentIndexAtBeat(map, beat)] ?? map[0];
}

export function secondsAt(map: TempoMap, beat: number): number {
  const segment = segmentAtBeat(map, beat);
  return segment.seconds + ((beat - segment.beat) * 60) / segment.bpm;
}

export function beatAt(map: TempoMap, seconds: number): number {
  let segment = map[0];
  for (const later of map) {
    if (later.seconds > seconds) break;
    segment = later;
  }
  return segment.beat + ((seconds - segment.seconds) * segment.bpm) / 60;
}

/** Bar 1 for beats before the program start. */
export function barAt(map: TempoMap, beat: number): MapBar {
  const index = segmentIndexAtBeat(map, beat);
  const segment = map[index] ?? map[0];
  const barBeats = segmentBarBeats(segment);
  const whole = Math.max(0, Math.floor((beat - segment.barBeat) / barBeats));
  const start = segment.barBeat + whole * barBeats;
  // A later segment that begins a bar of its own inside this one cuts it short.
  const cut = map
    .slice(index + 1)
    .find((later) => later.beat < start + barBeats && later.barBeat === later.beat);
  return {
    number: segment.bar + whole,
    start,
    length: cut ? cut.beat - start : barBeats,
  };
}

/** `number` counts from 1. */
function barStartOf(map: TempoMap, number: number): number {
  let holding = map[0];
  for (const segment of map) {
    if (segment.bar > number) break;
    holding = segment;
  }
  return holding.barBeat + Math.max(0, number - holding.bar) * segmentBarBeats(holding);
}

export function barsOn(map: TempoMap, beat: number, count: number): number {
  return barStartOf(map, barAt(map, beat).number + count);
}

/** Starts with the bar that holds `from`. */
export function barsBetween(map: TempoMap, from: number, end: number): MapBar[] {
  const bars: MapBar[] = [];
  let bar = barAt(map, Math.max(0, from));
  while (bar.start < end && bar.length > 0) {
    bars.push(bar);
    bar = barAt(map, bar.start + bar.length);
  }
  return bars;
}

/** Each from 1. */
function barBeatQuarter(map: TempoMap, quarters: number): [number, number, number] {
  const bar = barAt(map, quarters / 4);
  const inBar = Math.max(0, quarters - Math.round(bar.start * 4));
  return [bar.number, Math.floor(inBar / 4) + 1, (inBar % 4) + 1];
}

/** `1.1.1` at the program start. For a length see `formatBarLength`. */
export function formatBarPosition(map: TempoMap, beat: number): string {
  return barBeatQuarter(map, Math.floor(beat * 4)).join('.');
}

const BAR_POSITION = /^\s*(\d+)(?:[.,](\d+))?(?:[.,](\d+))?\s*$/;

/** Reads `bar.beat.quarter`; beat and quarter are optional. */
export function parseBarPosition(map: TempoMap, text: string): number | null {
  const match = BAR_POSITION.exec(text);
  if (!match) return null;
  const beat = Number(match[2] ?? 1) - 1;
  const quarter = Number(match[3] ?? 1) - 1;
  return barStartOf(map, Number(match[1])) + beat + quarter / 4;
}

/** Null for a valid position. */
export function barPositionError(map: TempoMap, text: string): string | null {
  const match = BAR_POSITION.exec(text);
  if (!match) return 'write bar.beat.quarter, like 9.1.1.';
  const number = Number(match[1]);
  const beat = Number(match[2] ?? 1);
  const quarter = Number(match[3] ?? 1);
  if (number < 1) return 'bars count from 1.';
  if (quarter < 1 || quarter > 4) return 'the quarter beat runs from 1 to 4.';
  const { length } = barAt(map, barStartOf(map, number));
  if (beat < 1 || beat - 1 + (quarter - 1) / 4 >= length) {
    return `bar ${number} holds ${length} beats, counted from 1.`;
  }
  return null;
}

/**
 * Where a dragged beat snaps to: the finest visible line of its bar, or the nearest bar line when zoomed out.
 * `quarter` (Alt) snaps to the quarter beat.
 */
export function timelineSnap(
  map: TempoMap,
  beatPx: number,
  quarter: boolean,
): (beat: number) => number {
  return (beat) => {
    if (quarter) return snapToGrid(beat);
    const bar = barAt(map, beat);
    const barBeats = segmentBarBeats(segmentAtBeat(map, bar.start));
    const grid = timelineGrid(beatPx, barBeats);
    if (grid.finest < barBeats) {
      const snapped = bar.start + snapToGrid(beat - bar.start, grid.finest);
      return Math.min(snapped, bar.start + bar.length);
    }
    const every = Math.max(1, Math.round(grid.bars / barBeats));
    const before = bar.number - ((bar.number - 1) % every);
    const from = barStartOf(map, before);
    const to = barStartOf(map, before + every);
    return beat - from < to - beat ? from : to;
  };
}

export function tempoText(bpm: number): string {
  return `${Number.isInteger(bpm) ? bpm : bpm.toFixed(1)} bpm`;
}

export function meterText(numerator: number, denominator: number): string {
  return `${numerator}/${denominator}`;
}
