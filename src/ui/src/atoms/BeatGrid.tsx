import type { CSSProperties } from 'react';
import { cx } from '../lib/cx';
import { timelineGrid } from '../lib/grid';
import { beatsPerBar } from '../lib/meter';
import type { TempoMap } from '../show/tempoMap';

/** A stretch of one meter. It always begins on a bar line. */
interface MeterRun {
  start: number;
  end: number;
  bar: number;
  barBeats: number;
}

/**
 * Markers with only a tempo are skipped, because they move no line. A marker with a meter always begins a
 * bar.
 */
function meterRuns(map: TempoMap): MeterRun[] {
  const starts = map.filter((segment) => segment.barBeat === segment.beat);
  return starts.map((segment, index) => ({
    start: segment.beat,
    end: starts[index + 1]?.beat ?? Infinity,
    bar: segment.bar,
    barBeats: beatsPerBar(segment.meterNumerator, segment.meterDenominator),
  }));
}

const BAR_COLOR = 'var(--beat-grid-bar)';
const BEAT_COLOR = 'var(--beat-grid-beat)';
const FINEST_COLOR = 'var(--beat-grid-finest)';

/** A 1px border in whole screen pixels: one at 125 %, two at 200 %. */
function linePx(): number {
  return Math.max(1, Math.floor(window.devicePixelRatio)) / window.devicePixelRatio;
}

/**
 * Lines every `spacing` beats, starting anew every `period` beats. A gradient repeats exactly, while tiles of
 * a fractional width would drift.
 */
function lines(color: string, period: number, spacing: number, beatPx: number): string {
  const stops: string[] = [];
  const wide = linePx();
  for (let beat = 0; beat < period - 1e-9; beat += spacing) {
    const x = beat * beatPx;
    const next = Math.min(beat + spacing, period) * beatPx;
    stops.push(`${color} ${x}px ${x + wide}px`, `transparent ${x + wide}px ${next}px`);
  }
  return `repeating-linear-gradient(to right, ${stops.join(', ')})`;
}

/**
 * Bar, beat and quarter-beat lines behind a timeline lane, drawn as CSS backgrounds, one per stretch of a
 * meter. The beats count from the start of each bar, so after a bar of 7/8 they fall in the middle of a
 * program beat. When bars get too narrow, only every second, fourth and so on keeps its line.
 */
export function BeatGrid({
  width,
  beatPx,
  map,
  startBeat = 0,
  strong = false,
}: {
  width: number;
  beatPx: number;
  map: TempoMap;
  /** The program beat at the left edge. */
  startBeat?: number;
  /** For clearer lines behind a curve. */
  strong?: boolean;
}) {
  const endBeat = startBeat + (beatPx > 0 ? width / beatPx : 0);
  const runs = meterRuns(map).filter((run) => run.start < endBeat && run.end > startBeat);
  return (
    <div className={cx('beat-grid', strong && 'is-strong')} style={{ width }}>
      {runs.map((run) => {
        const grid = timelineGrid(beatPx, run.barBeats);
        const every = Math.max(1, Math.round(grid.bars / run.barBeats));
        // The first line is a bar that the thinned grid keeps, at or before the start of the run.
        const first = run.start - ((run.bar - 1) % every) * run.barBeats;
        const left = Math.max(run.start, startBeat);
        const right = Math.min(run.end, endBeat);
        // Lines finer than a bar start anew with each bar.
        const inBars = (color: string, spacing: number) =>
          spacing < run.barBeats
            ? lines(color, run.barBeats, spacing, beatPx)
            : lines(color, grid.bars, grid.bars, beatPx);
        const style = {
          '--beat-grid-bar-lines': lines(BAR_COLOR, grid.bars, grid.bars, beatPx),
          '--beat-grid-beat-lines': inBars(BEAT_COLOR, grid.beats),
          '--beat-grid-finest-lines': inBars(FINEST_COLOR, grid.finest),
        } as CSSProperties;
        return (
          <div
            key={run.start}
            className="beat-grid-run"
            style={{ left: (left - startBeat) * beatPx, width: (right - left) * beatPx }}
          >
            <div
              className="beat-grid-lines"
              style={{ ...style, left: (first - left) * beatPx, right: 0 }}
            />
          </div>
        );
      })}
    </div>
  );
}
