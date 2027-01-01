import { useEffect, useState, type MouseEvent } from 'react';
import { CommitField } from '../../atoms/CommitField';
import { cx } from '../../lib/cx';
import { meterError, parseMeter } from '../../lib/meter';
import { siblingNumbers } from '../../lib/siblingNames';
import { oneLine } from '../../lib/textFields';
import type { Marker, Program, ProgramRules } from '../../protocol/wireTypes';
import { isStartMarker, markersInOrder, markerValues, nameBefore } from '../../show/programMarkers';
import {
  barsBetween,
  meterText,
  segmentAtBeat,
  segmentBefore,
  segmentBarBeats,
  type TempoMap,
} from '../../show/tempoMap';
import { commands } from '../../state/commands';
import { markerFieldId, type MarkerValue } from '../../state/commands/programMarkers';
import { useEngineStore } from '../../state/connectedStores';
import { useUiStore } from '../../state/uiStore';
import { useSelection } from '../../state/useShowViews';
import { STRIP_WAVE_H } from './layout';
import { markerMenuItems, openMarkerField, type MarkerDrag, type StripMenu } from './markerDrag';

/** With less room only every second, fourth and so on bar gets a number. */
const BAR_LABEL_MIN_PX = 28;
/** The width of a figure at 11px, and the padding before a number. */
const FIGURE_PX = 6.6;
const NUMBER_PAD_PX = 4;

/** Must match `.time-strip-marker-text`. */
const NAME_FONT = '500 11px "Chivo Variable"';
const VALUE_FONT = '400 11px "Chivo Mono Variable"';
const TEXT_PAD_PX = 4;
const WORD_GAP_PX = 4;
/** To the line of the next marker in the same row. */
const TEXT_GAP_PX = 2;
/** The waveform holds rows of 14px below a margin of 2px. */
const ROW_H = 14;
const ROW_TOP = 2;
const ROWS = Math.floor((STRIP_WAVE_H - ROW_TOP) / ROW_H);

/**
 * The bar numbers. They thin out in powers of two when bars are narrow. A bar that a marker cuts short is
 * hatched.
 */
export function RulerBand({
  map,
  beatPx,
  width,
}: {
  map: TempoMap;
  beatPx: number;
  width: number;
}) {
  const numbers: { bar: number; left: number }[] = [];
  const shortened: { start: number; end: number }[] = [];
  let lastRight = -Infinity;
  for (const bar of barsBetween(map, 0, width / beatPx)) {
    const barBeats = segmentBarBeats(segmentAtBeat(map, bar.start));
    if (bar.length < barBeats) shortened.push({ start: bar.start, end: bar.start + bar.length });
    let every = 1;
    while (barBeats * beatPx > 0 && every * barBeats * beatPx < BAR_LABEL_MIN_PX) every *= 2;
    const left = bar.start * beatPx;
    if ((bar.number - 1) % every !== 0 || left < lastRight) continue;
    numbers.push({ bar: bar.number, left });
    lastRight = left + NUMBER_PAD_PX + String(bar.number).length * FIGURE_PX;
  }
  return (
    <div className="time-strip-bars" aria-hidden>
      {shortened.map(({ start, end }) => (
        <div
          key={start}
          className="time-strip-short-bar"
          style={{ left: start * beatPx, width: (end - start) * beatPx }}
        />
      ))}
      {numbers.map((number) => (
        <div key={number.bar} className="time-strip-bar" style={{ left: number.left }}>
          {number.bar}
        </div>
      ))}
    </div>
  );
}

let measureContext: CanvasRenderingContext2D | null | undefined;

/** As the page draws it. */
function textWidth(text: string, font: string): number {
  measureContext ??= document.createElement('canvas').getContext('2d');
  if (!measureContext) return text.length * 7;
  measureContext.font = font;
  return measureContext.measureText(text).width;
}

interface MarkerText {
  marker: Marker;
  /** In px of the timeline. */
  x: number;
  /** Tells markers of the same name apart. */
  number: number | undefined;
  /** Tempo and meter. */
  values: string[];
  width: number;
}

/** `room` is the width up to the next line in its row. */
interface MarkerPlace extends MarkerText {
  row: number;
  room: number | undefined;
}

/**
 * Puts each text beside its line, one row lower if it would run into the one before. If no row is free, it
 * cuts the text that ends first.
 */
function markerPlaces(texts: readonly MarkerText[], rows: number): MarkerPlace[] {
  const places: MarkerPlace[] = [];
  const lastInRow: (MarkerPlace | undefined)[] = Array.from({ length: rows }, () => undefined);
  const rowEnd = (row: number) => {
    const last = lastInRow[row];
    return last ? last.x + Math.min(last.width, last.room ?? last.width) : -Infinity;
  };
  for (const text of texts) {
    let row = lastInRow.findIndex((_, at) => rowEnd(at) + TEXT_GAP_PX <= text.x);
    if (row < 0) {
      row = 0;
      for (let at = 1; at < rows; at++) if (rowEnd(at) < rowEnd(row)) row = at;
      const cut = lastInRow[row];
      if (cut) cut.room = Math.max(0, text.x - cut.x - TEXT_GAP_PX);
    }
    const place: MarkerPlace = { ...text, row, room: undefined };
    lastInRow[row] = place;
    places.push(place);
  }
  return places;
}

/** In the order in which they are drawn. */
function markerTexts(
  program: Program,
  beatPx: number,
  beatOf: (marker: Marker) => number,
): MarkerText[] {
  const ordered = markersInOrder(program)
    .map((marker) => ({ marker, beat: beatOf(marker) }))
    .sort((left, right) => left.beat - right.beat);
  const named = ordered.flatMap(({ marker }) =>
    marker.name === undefined ? [] : [{ id: marker.id, name: marker.name }],
  );
  const numbers = siblingNumbers(named);
  return ordered.map(({ marker, beat }) => {
    const number = numbers.get(marker.id);
    const name = marker.name === undefined ? '' : `${marker.name}${number ? ` ${number}` : ''}`;
    const values = markerValues(marker);
    const valuesWidth = values.reduce(
      (sum, value, index) =>
        sum + (index > 0 || name ? WORD_GAP_PX : 0) + textWidth(value, VALUE_FONT),
      0,
    );
    const width = 2 * TEXT_PAD_PX + (name ? textWidth(name, NAME_FONT) : 0) + valuesWidth;
    return { marker, x: beat * beatPx, number, values, width };
  });
}

/** The program markers over the waveform, each a line with its name, tempo and meter. */
export function MarkerLines({
  program,
  map,
  beatPx,
  drag,
  bottomRowTaken,
  onMenu,
}: {
  program: Program;
  map: TempoMap;
  beatPx: number;
  drag: MarkerDrag;
  /** A message fills the bottom row of an empty strip, so the texts keep to the rows above. */
  bottomRowTaken: boolean;
  onMenu: (menu: StripMenu) => void;
}) {
  const selection = useSelection();
  const openField = useUiStore((s) => s.inlineRenameId);
  const rules = useEngineStore((s) => s.catalog.program);
  // The widths change once the fonts have loaded.
  const [, setFontsLoaded] = useState(false);
  useEffect(() => {
    void document.fonts.ready.then(() => setFontsLoaded(true));
  }, []);
  const places = markerPlaces(
    markerTexts(program, beatPx, drag.beatOf),
    bottomRowTaken ? ROWS - 1 : ROWS,
  );
  const menu = (e: MouseEvent, marker: Marker) => {
    e.preventDefault();
    e.stopPropagation();
    useUiStore.getState().select({ kind: 'marker', programId: program.id, markerId: marker.id });
    onMenu({ x: e.clientX, y: e.clientY, items: markerMenuItems(program.id, marker) });
  };
  return (
    <>
      {places.map(({ marker, x, row, room, number, values, width }) => {
        const picked = selection?.kind === 'marker' && selection.markerId === marker.id;
        const start = isStartMarker(marker);
        const full = [marker.name, ...values].filter(Boolean).join(' ');
        const cut = room !== undefined && room < width;
        const value = MARKER_VALUES.find((item) => openField === markerFieldId(marker.id, item));
        return (
          <div key={marker.id} className="time-strip-marker">
            <div
              className={cx('time-strip-marker-text', picked && 'selected', start && 'is-start')}
              style={{ left: x, top: ROW_TOP + row * ROW_H, maxWidth: room }}
              title={cut ? full : undefined}
              onPointerDown={(e) => drag.begin(e, marker)}
              onDoubleClick={(e) => {
                e.stopPropagation();
                openMarkerField(program.id, marker.id, 'name');
              }}
              onContextMenu={(e) => menu(e, marker)}
            >
              {marker.name === undefined ? null : (
                <span className="time-strip-marker-name">
                  {marker.name}
                  {number === undefined ? null : <span className="name-number"> {number}</span>}
                </span>
              )}
              {values.map((item) => {
                const [figure, unit] = item.split(' ');
                return (
                  <span key={item} className="time-strip-marker-value">
                    {figure}
                    {unit ? <span className="figure-word">{unit}</span> : null}
                  </span>
                );
              })}
            </div>
            <div
              className={cx('time-strip-marker-line', picked && 'selected', start && 'is-start')}
              style={{ left: x }}
              onPointerDown={(e) => drag.begin(e, marker)}
              onContextMenu={(e) => menu(e, marker)}
            />
            {value ? (
              <MarkerField
                program={program}
                map={map}
                rules={rules}
                marker={marker}
                value={value}
                x={x}
              />
            ) : null}
          </div>
        );
      })}
    </>
  );
}

const MARKER_VALUES: readonly MarkerValue[] = ['name', 'tempo', 'meter'];

/** By the value it edits. */
const FIELD_WIDTH: Readonly<Record<MarkerValue, number>> = { name: 120, tempo: 64, meter: 52 };

/** How a field at a marker reads and writes one value. */
interface FieldRule {
  ariaLabel: string;
  /** '' if the marker does not set the value. */
  shown: string;
  /** What applies without a value here, shown as a placeholder. */
  holding: string;
  /** Null when the text is accepted. '' removes the value. */
  refusal: (text: string) => string | null;
  /** '' for no value. */
  commit: (text: string) => void;
  /** The name of the field in the Log. */
  field: string;
}

function fieldRule(
  program: Program,
  map: TempoMap,
  rules: ProgramRules,
  marker: Marker,
  value: MarkerValue,
): FieldRule {
  // The segment before it, which holds if the marker does not set the value.
  const holding = segmentBefore(map, marker.beat);
  const start = isStartMarker(marker);
  switch (value) {
    case 'name':
      return {
        ariaLabel: 'Marker name',
        shown: marker.name ?? '',
        holding: nameBefore(program, marker.beat) ?? '',
        refusal: () => null,
        commit: (text) => commands.setMarkerName(program.id, marker.id, text === '' ? null : text),
        field: 'Name',
      };
    case 'tempo':
      return {
        ariaLabel: 'Marker tempo in bpm',
        shown: marker.bpm === undefined ? '' : String(marker.bpm),
        holding: String(holding.bpm),
        refusal: (text) => {
          if (text.trim() === '') {
            return start ? 'the marker at the start of the program always sets a tempo.' : null;
          }
          return Number.isFinite(Number(text)) ? null : 'write a tempo in bpm, like 124.';
        },
        commit: (text) => {
          if (text === '') {
            commands.setMarkerTempo(program.id, marker.id, null);
            return;
          }
          // Limited to the range of the engine.
          const typed = Math.min(rules.maxBpm, Math.max(rules.minBpm, Number(text)));
          commands.setMarkerTempo(program.id, marker.id, typed);
        },
        field: 'Tempo',
      };
    case 'meter':
      return {
        ariaLabel: 'Marker meter, as 7/8',
        shown:
          marker.meter === undefined
            ? ''
            : meterText(marker.meter.numerator, marker.meter.denominator),
        holding: meterText(holding.meterNumerator, holding.meterDenominator),
        refusal: (text) => {
          if (text.trim() === '') {
            return start ? 'the marker at the start of the program always sets a meter.' : null;
          }
          return meterError(text, rules);
        },
        commit: (text) => {
          const meter = parseMeter(text);
          commands.setMarkerMeter(
            program.id,
            marker.id,
            meter && { numerator: meter.num, denominator: meter.den },
          );
        },
        field: 'Meter',
      };
  }
}

/**
 * A field at the marker for one of its values. An empty field shows what applies there; clearing it removes
 * the value, except for tempo and meter of the start marker.
 */
function MarkerField({
  program,
  map,
  rules,
  marker,
  value,
  x,
}: {
  program: Program;
  map: TempoMap;
  rules: ProgramRules;
  marker: Marker;
  value: MarkerValue;
  x: number;
}) {
  const clearInlineRename = useUiStore((s) => s.clearInlineRename);
  const rule = fieldRule(program, map, rules, marker, value);
  return (
    <div
      className="time-strip-marker-field"
      style={{ left: x + 1, width: FIELD_WIDTH[value] }}
      onPointerDown={(e) => e.stopPropagation()}
      onClick={(e) => e.stopPropagation()}
      onDoubleClick={(e) => e.stopPropagation()}
    >
      <CommitField
        className="inline-edit-field"
        value={rule.shown}
        placeholder={rule.holding}
        ariaLabel={rule.ariaLabel}
        autoFocus
        selectOnMount
        sanitize={oneLine}
        check={{ field: rule.field, refusal: rule.refusal }}
        onCommit={rule.commit}
        onEscape={clearInlineRename}
        onBlurDone={clearInlineRename}
      />
    </div>
  );
}
