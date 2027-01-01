import { useCallback, useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import { flushSync } from 'react-dom';
import { BeatGrid } from '../../atoms/BeatGrid';
import { ZoomScrollbar } from '../../molecules/ZoomScrollbar';
import { useElementSize } from '../../hooks/useElementSize';
import { isZoomWheel } from '../../lib/commandKey';
import { curveShareY } from '../../lib/automationPath';
import { scaleShare } from '../../lib/curveScale';
import { clamp } from '../../lib/clamp';
import { cx } from '../../lib/cx';
import { wholeNumberText } from '../../lib/controlScalars';
import { beatShift } from '../../lib/grid';
import { isStraightNoteValue } from '../../lib/noteValueChoices';
import { readingText } from '../../lib/readUnits';
import type { Clip, NoteValue } from '../../protocol/wireTypes';
import type { ClipCurveLane } from '../../show/clipCurves';
import { useLiveStore } from '../../state/connectedStores';
import type { LiveState } from '../../state/liveStore';
import { useUiStore } from '../../state/uiStore';
import { CurveFades } from './CurveFades';
import { CURVE_FIELD_PAD_PX } from './layout';
import { barsBetween, segmentAtBeat, segmentBarBeats, type TempoMap } from '../../show/tempoMap';

const RULER_H = 18;
/** `--ui-scrollbar` in the CSS. */
const SCROLLBAR_H = 12;
/** With less room some numbers are left out. */
const MIN_LABEL_PX = 28;
/** With less room some labels are left out. */
const MIN_STEP_PX = 12;
/** The same for every curve, so the display does not move. */
const SCALE_W = 56;

/** The range of the curve starts `CURVE_FIELD_PAD_PX` inside the top and bottom. */
export interface PlotSize {
  width: number;
  height: number;
  beatPx: number;
}

const PAD = CURVE_FIELD_PAD_PX;

/** The visible stretch. `view.scrollLeft / beatPx` is the beat at the left edge. */
export interface ShownStretch extends PlotSize {
  view: HTMLDivElement;
}

/** `share` is its height from the bottom. */
interface ScaleLabel {
  text: string;
  share: number;
  /**
   * For note values: all labels of the lowest tier that fits are printed. Without a tier, labels that are too
   * close are left out one by one.
   */
  tier?: NoteValueTier;
}

/**
 * `everySecondStraight` is 16/1, 4/1, 1/1, 1/4, 1/16 and 1/64. A label also belongs to the tiers before its
 * own. All straight values would need as much room as `all`, because the long ones have no triplets between
 * them.
 */
const NOTE_VALUE_TIERS = ['all', 'everySecondStraight'] as const;
type NoteValueTier = (typeof NOTE_VALUE_TIERS)[number];

interface Scale {
  /** From the bottom. */
  labels: readonly ScaleLabel[];
  /** Set in the mono font. */
  figures: boolean;
  /** Each step gets a line across the display. */
  stepLines: boolean;
  /** Shows the color wheel. */
  hue: boolean;
  /** Printed once below the scale. */
  unit: string | null;
}

const NO_SCALE: Scale = { labels: [], figures: false, stepLines: false, hue: false, unit: null };

const evenLabels = (texts: readonly string[]): ScaleLabel[] =>
  texts.map((text, index) => ({ text, share: index / Math.max(1, texts.length - 1) }));

/** Each with the last tier it belongs to. */
function noteValueLabels(texts: readonly string[], values: readonly NoteValue[]): ScaleLabel[] {
  let straightCount = 0;
  return evenLabels(texts).map((label, index) => {
    const value = values[index];
    if (!value || !isStraightNoteValue(value)) return { ...label, tier: 'all' };
    straightCount += 1;
    return { ...label, tier: straightCount % 2 === 1 ? 'everySecondStraight' : 'all' };
  });
}

/** With its unit for a percent, as a word for a temperature; `ms` is printed apart. */
function figureOf(lane: ClipCurveLane, value: number): string {
  // The gutter is narrow, so the ends of a temperature are only words.
  if (lane.reading === 'temperature')
    return value === 0.5 ? 'Neutral' : value < 0.5 ? 'Warm' : 'Cold';
  return lane.reading
    ? readingText(lane.reading, value)
    : wholeNumberText(lane.range, value).figure;
}

/** Bottom, middle and top, or on a log scale the ends and every power of ten. */
function rangeLabels(lane: ClipCurveLane): ScaleLabel[] {
  const { min, max } = lane.range;
  if (!lane.logScale) return evenLabels([min, (min + max) / 2, max].map((v) => figureOf(lane, v)));
  const values = [min];
  for (let ten = 10; ten < max; ten *= 10) if (ten > min) values.push(ten);
  values.push(max);
  return values.map((value) => ({
    text: figureOf(lane, value),
    share: scaleShare(value, lane.range, true),
  }));
}

/** A percent has its unit in every figure. */
const rangeUnit = (lane: ClipCurveLane): string | null =>
  lane.reading ? null : (lane.range.unit ?? null);

/** Note values and scenes print their steps, everything else some figures. */
function laneScale(lane: ClipCurveLane | null): Scale {
  if (!lane) return NO_SCALE;
  if (lane.options) {
    return {
      labels: lane.noteValues
        ? noteValueLabels(lane.options, lane.noteValues)
        : evenLabels(lane.options),
      figures: lane.noteValues !== undefined,
      stepLines: true,
      hue: false,
      unit: null,
    };
  }
  return {
    labels: rangeLabels(lane),
    figures: true,
    stepLines: false,
    hue: lane.reading === 'hue',
    unit: rangeUnit(lane),
  };
}

/** The most a clip can be enlarged. */
const LEAST_SHOWN_BEATS = 1;
/** Per notch of Ctrl+wheel. */
const ZOOM_PER_NOTCH = 1.25;

/** As a factor for a clip of `length` beats. */
const mostZoom = (length: number) => Math.max(1, length / LEAST_SHOWN_BEATS);

/**
 * The display of a curve with the grid of the program, the bar numbers, the playhead, the fades
 * (`CurveFades`) and the scale on the left (`laneScale`). The caller draws the curve with `plot`.
 *
 * Ctrl+wheel and the scrollbar zoom; a double-click on its thumb shows the whole clip. Zoom and scroll are
 * kept per clip (`curveViews`).
 */
export function CurveDisplay({
  clip,
  lane,
  map,
  startBeat,
  playingBeat,
  onFadesChange,
  backdrop,
  plot,
}: {
  clip: Clip;
  /** Null while no value follows a curve. */
  lane: ClipCurveLane | null;
  /** The map of the program, or for a perform clip only its first meter. */
  map: TempoMap;
  /** In beats of the program, 0 for a perform clip. */
  startBeat: number;
  /** In beats from the start of the clip, or null. */
  playingBeat: (live: LiveState) => number | null;
  /** After a fade was dragged. Without it the clip has no fades (Scene). */
  onFadesChange?: (clip: Clip) => void;
  /** Drawn behind grid and curve: the program audio in Arrange. */
  backdrop?: (shown: ShownStretch) => ReactNode;
  plot: (size: PlotSize) => ReactNode;
}) {
  const rootRef = useRef<HTMLDivElement>(null);
  const viewRef = useRef<HTMLDivElement | null>(null);
  // Also as state, for the backdrop that follows its scroll.
  const [shownView, setShownView] = useState<HTMLDivElement | null>(null);
  const attachView = useCallback((el: HTMLDivElement | null) => {
    viewRef.current = el;
    setShownView(el);
  }, []);
  const box = useElementSize(rootRef);
  const storedZoom = useUiStore((s) => s.curveViews[clip.id]?.zoom ?? 1);
  const setCurveView = useUiStore((s) => s.setCurveView);
  const scale = laneScale(lane);
  const viewWidth = Math.max(0, box.width - SCALE_W);
  const zoom = clamp(storedZoom, 1, mostZoom(clip.length));
  const zoomed = zoom > 1;
  const height = Math.max(0, box.height - RULER_H - SCROLLBAR_H);
  const width = viewWidth * zoom;
  const beatPx = width / Math.max(1e-6, clip.length);

  // Once the display has its width.
  const restored = useRef(false);
  useLayoutEffect(() => {
    const view = viewRef.current;
    if (restored.current || !view || viewWidth <= 0) return;
    restored.current = true;
    const firstBeat = useUiStore.getState().curveViews[clip.id]?.firstBeat ?? 0;
    view.scrollLeft = firstBeat * beatPx;
  }, [shownView, clip.id, viewWidth, beatPx]);

  const [scrollLeft, setScrollLeft] = useState(0);
  const onScroll = () => {
    const view = viewRef.current;
    if (!view) return;
    setScrollLeft(view.scrollLeft);
    setCurveView(clip.id, { zoom, firstBeat: view.scrollLeft / beatPx });
  };

  /** At the zoom limit the end named by `keep` stays. */
  const showBeats = (first: number, last: number, keep: 'first' | 'last' = 'first') => {
    const view = viewRef.current;
    if (!view || viewWidth <= 0) return;
    const next = clamp(clip.length / Math.max(1e-6, last - first), 1, mostZoom(clip.length));
    const span = clip.length / next;
    const start = clamp(keep === 'last' ? last - span : first, 0, clip.length - span);
    const nextBeatPx = (viewWidth * next) / clip.length;
    flushSync(() => setCurveView(clip.id, { zoom: next, firstBeat: start }));
    view.scrollLeft = start * nextBeatPx;
    setScrollLeft(view.scrollLeft);
  };

  // Not passive, or the page itself would zoom or scroll.
  useEffect(() => {
    const view = viewRef.current;
    if (!view) return;
    const onWheel = (e: WheelEvent) => {
      if (isZoomWheel(e)) {
        e.preventDefault();
        const next = clamp(
          zoom * (e.deltaY < 0 ? ZOOM_PER_NOTCH : 1 / ZOOM_PER_NOTCH),
          1,
          mostZoom(clip.length),
        );
        if (next === zoom) return;
        const x = e.clientX - view.getBoundingClientRect().left;
        const beatUnder = (view.scrollLeft + x) / beatPx;
        const nextBeatPx = (viewWidth * next) / clip.length;
        flushSync(() =>
          setCurveView(clip.id, { zoom: next, firstBeat: beatUnder - x / nextBeatPx }),
        );
        view.scrollLeft = beatUnder * nextBeatPx - x;
        return;
      }
      if (!zoomed || Math.abs(e.deltaX) >= Math.abs(e.deltaY)) return;
      e.preventDefault();
      view.scrollLeft += e.deltaY;
    };
    view.addEventListener('wheel', onWheel, { passive: false });
    return () => view.removeEventListener('wheel', onWheel);
  }, [shownView, zoom, zoomed, beatPx, viewWidth, clip.id, clip.length, setCurveView]);

  return (
    <div className="curve-display" ref={rootRef}>
      {viewWidth > 0 && height > 0 ? (
        <>
          <ScaleGutter scale={scale} width={SCALE_W} height={height} />
          {scale.unit ? (
            <span className="curve-display-unit" style={{ top: height, width: SCALE_W }}>
              {scale.unit}
            </span>
          ) : null}
          <div
            className="curve-display-view"
            ref={attachView}
            style={{ left: SCALE_W, width: viewWidth }}
            onScroll={onScroll}
          >
            <div className="curve-display-content" style={{ width, height: height + RULER_H }}>
              <div className="curve-display-plot" style={{ width, height }}>
                {shownView
                  ? backdrop?.({ width: viewWidth, height, beatPx, view: shownView })
                  : null}
                <BeatGrid width={width} beatPx={beatPx} map={map} startBeat={startBeat} strong />
                <div
                  className="curve-display-range"
                  style={{ top: PAD, width, height: Math.max(0, height - 2 * PAD + 1) }}
                />
                {scale.stepLines ? (
                  <svg className="curve-display-marks" width={width} height={height} aria-hidden>
                    {scale.labels.map((label, index) => {
                      const y = curveShareY(label.share, height, PAD);
                      return (
                        <line
                          key={index}
                          className="curve-display-step"
                          x1={0}
                          y1={y}
                          x2={width}
                          y2={y}
                        />
                      );
                    })}
                  </svg>
                ) : null}
                {onFadesChange ? (
                  <CurveFades
                    clip={clip}
                    size={{ width, height, beatPx }}
                    pad={PAD}
                    onChange={onFadesChange}
                  />
                ) : null}
                {plot({ width, height, beatPx })}
                <ClipPlayhead playingBeat={playingBeat} beatPx={beatPx} />
              </div>
              <BarNumbers
                top={height}
                left={0}
                width={width}
                beatPx={beatPx}
                map={map}
                startBeat={startBeat}
                length={clip.length}
              />
            </div>
          </div>
          <ZoomScrollbar
            style={{ position: 'absolute', left: SCALE_W, top: height + RULER_H }}
            width={viewWidth}
            firstBeat={scrollLeft / beatPx}
            shownBeats={clip.length / zoom}
            length={clip.length}
            onScrollTo={(first) => {
              const view = viewRef.current;
              if (view) view.scrollLeft = first * beatPx;
            }}
            onShow={showBeats}
            onShowWhole={() => showBeats(0, clip.length)}
          />
        </>
      ) : null}
    </div>
  );
}

/** `ys` starts at the bottom. */
const keepApart = (ys: readonly number[]) =>
  ys.every((y, index) => index === 0 || (ys[index - 1] ?? Infinity) - y >= MIN_STEP_PX);

/** If not even the last tier fits, its labels are thinned out like others. */
function printedTierLabels(labels: readonly ScaleLabel[], height: number): Set<number> {
  const inTier = (tier: NoteValueTier) =>
    labels.flatMap((label, index) =>
      NOTE_VALUE_TIERS.indexOf(label.tier ?? 'all') >= NOTE_VALUE_TIERS.indexOf(tier)
        ? [index]
        : [],
    );
  const fits = NOTE_VALUE_TIERS.map(inTier).find((indexes) =>
    keepApart(indexes.map((index) => curveShareY(labels[index]?.share ?? 0, height, PAD))),
  );
  return fits ? new Set(fits) : skippedLabels(labels, height, inTier('everySecondStraight'));
}

function ScaleGutter({ scale, width, height }: { scale: Scale; width: number; height: number }) {
  const printed = scale.labels.some((label) => label.tier)
    ? printedTierLabels(scale.labels, height)
    : skippedLabels(scale.labels, height);
  return (
    <div
      className={cx('curve-display-scale', scale.figures && 'is-figures', scale.hue && 'has-hue')}
      style={{ width, height }}
    >
      {scale.hue ? (
        <span className="curve-display-hue" style={{ top: PAD, height: height - 2 * PAD }} />
      ) : null}
      {scale.labels.map((label, index) =>
        printed.has(index) ? (
          <span
            key={index}
            className="curve-display-scale-step shortens"
            style={{ top: curveShareY(label.share, height, PAD) }}
            title={label.text}
          >
            {label.text}
          </span>
        ) : null,
      )}
    </div>
  );
}

/** The top label is always printed. `candidates` limits the choice. */
function skippedLabels(
  labels: readonly ScaleLabel[],
  height: number,
  candidates: readonly number[] = labels.map((_, index) => index),
): Set<number> {
  const printed = new Set<number>();
  let lastY = Infinity;
  let lastIndex = -1;
  candidates.forEach((index, place) => {
    const y = curveShareY(labels[index]?.share ?? 0, height, PAD);
    if (lastY - y >= MIN_STEP_PX) {
      printed.add(index);
      lastY = y;
      lastIndex = index;
    } else if (place === candidates.length - 1 && printed.size > 1) {
      // The top label replaces the one below it, but never the bottom one.
      printed.delete(lastIndex);
      printed.add(index);
    }
  });
  return printed;
}

/** The only part that follows every live frame. */
function ClipPlayhead({
  playingBeat,
  beatPx,
}: {
  playingBeat: (live: LiveState) => number | null;
  beatPx: number;
}) {
  const beat = useLiveStore(playingBeat);
  return beat === null ? null : (
    <div className="playhead" style={{ transform: beatShift(beat, beatPx) }} />
  );
}

/** Those inside the clip. */
function BarNumbers({
  top,
  left,
  width,
  beatPx,
  map,
  startBeat,
  length,
}: {
  top: number;
  left: number;
  width: number;
  beatPx: number;
  map: TempoMap;
  /** The program beat at the left edge. */
  startBeat: number;
  /** In beats. */
  length: number;
}) {
  // Thinned in powers of two from bar 1, so the numbers fall on 1, 5, 9 and on the lines of the grid. The
  // tolerance is for rounding errors at the start of the clip.
  const labels: { bar: number; clipBeat: number }[] = [];
  for (const bar of barsBetween(map, startBeat, startBeat + length)) {
    const clipBeat = bar.start - startBeat;
    if (clipBeat < -1e-6) continue;
    const barPx = segmentBarBeats(segmentAtBeat(map, bar.start)) * beatPx;
    let every = 1;
    while (barPx > 0 && every * barPx < MIN_LABEL_PX) every *= 2;
    if ((bar.number - 1) % every === 0)
      labels.push({ bar: bar.number, clipBeat: Math.max(0, clipBeat) });
  }
  return (
    <div className="curve-display-ruler" style={{ top, left, width, height: RULER_H }}>
      {labels.map(({ bar, clipBeat }) => (
        <span key={bar} className="curve-display-bar" style={{ left: clipBeat * beatPx }}>
          {bar}
        </span>
      ))}
    </div>
  );
}
