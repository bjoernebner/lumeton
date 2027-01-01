import { useRef, type CSSProperties, type PointerEvent } from 'react';
import { BankFrameOutline } from '../../atoms/BankFrameOutline';
import { Tooltip } from '../../atoms/Tooltip';
import { useHoverTooltip } from '../../hooks/useHoverTooltip';
import { clampWindowStart } from '../../lib/movingWindow';
import { RIGHT_COLUMN_W, TOP_ROW_H } from '../../lib/rowGeometry';
import type { BankFrame, Group, Track } from '../../protocol/wireTypes';
import { accentColorCss } from '../../theme/colorPalette';
import { commands } from '../../state/commands';
import { useLiveStore } from '../../state/connectedStores';
import { trackPlaces } from '../../state/uiLayout';
import { useUiStore } from '../../state/uiStore';
import {
  MINI_GRID_CELL,
  miniGridAxis,
  windowStartCentering,
  type PagedWindow,
  type TrackWindow,
} from './performGeometry';

/** Keeps the frame around the outer cells from being cut off. */
const PAD_X = 6;
const PAD_Y = 4;
const CORNER_W = RIGHT_COLUMN_W;
const CORNER_H = TOP_ROW_H - 1;

/** The first column and row and the number of each. */
interface FramePlaces {
  column: number;
  row: number;
  columns: number;
  rows: number;
}

interface FrameDrag {
  x: number;
  y: number;
  column: number;
  row: number;
}

/**
 * The overview of all pads of the active program. The frame shows the bank of the connected controllers, or
 * the visible pads if there are none. A click or a drag moves it, and with it the bank or the view. It
 * launches nothing.
 */
export function MiniGrid({
  tracks,
  groups,
  rows,
  columns,
  pads,
  bank,
  cueNames,
}: {
  tracks: readonly Track[];
  groups: readonly Group[];
  rows: number;
  columns: TrackWindow;
  pads: PagedWindow;
  bank: BankFrame | null;
  cueNames: readonly (string | null)[];
}) {
  const setTrackStart = useUiStore((s) => s.setTrackWindowStart);
  const setPadStart = useUiStore((s) => s.setPadWindowStart);
  // As one string, so the cells only render when it changes and not on every frame.
  const playing = useLiveStore((s) =>
    s.performs
      .flatMap((view) =>
        [view.row, view.coveredRow].flatMap((row) =>
          row === null ? [] : [`${view.trackId}/${row}`],
        ),
      )
      .join(' '),
  );
  const drag = useRef<FrameDrag | null>(null);
  const sentBank = useRef<string | null>(null);

  if (tracks.length === 0 || rows === 0) return null;
  const playingPlaces = new Set(playing.split(' '));

  const frame: FramePlaces = bank
    ? {
        column: bank.column,
        row: bank.row,
        columns: Math.min(bank.columns, tracks.length - bank.column),
        rows: Math.min(bank.rows, rows - bank.row),
      }
    : {
        column: columns.start,
        row: pads.start,
        columns: Math.min(columns.size, tracks.length - columns.start),
        rows: pads.size,
      };
  const across = miniGridAxis(
    tracks.length,
    CORNER_W - 2 * PAD_X,
    MINI_GRID_CELL.max.width,
    MINI_GRID_CELL.min.width,
    frame.column,
    frame.columns,
  );
  const upright = miniGridAxis(
    rows,
    CORNER_H - 2 * PAD_Y,
    MINI_GRID_CELL.max.height,
    MINI_GRID_CELL.min.height,
    frame.row,
    frame.rows,
  );
  const pitchX = across.cell + across.gap;
  const pitchY = upright.cell + upright.gap;

  const moveFrame = (column: number, row: number) => {
    if (bank) {
      const held = {
        column: clampWindowStart(column, bank.columns, tracks.length),
        row: clampWindowStart(row, bank.rows, rows),
      };
      const sent = `${held.column}/${held.row}`;
      if (sent === sentBank.current) return;
      sentBank.current = sent;
      commands.setBank(held.column, held.row);
    } else {
      setTrackStart(clampWindowStart(column, columns.size, trackPlaces(tracks.length)));
      setPadStart(clampWindowStart(row, pads.size, rows));
    }
  };

  const placeAt = (e: PointerEvent<HTMLDivElement>) => {
    const box = e.currentTarget.getBoundingClientRect();
    const column = Math.floor((e.clientX - box.left + across.offset) / pitchX);
    const row = Math.floor((e.clientY - box.top + upright.offset) / pitchY);
    return {
      column: Math.max(0, Math.min(tracks.length - 1, column)),
      row: Math.max(0, Math.min(rows - 1, row)),
    };
  };

  const onPointerDown = (e: PointerEvent<HTMLDivElement>) => {
    if (e.button !== 0) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    sentBank.current = bank ? `${bank.column}/${bank.row}` : null;
    const place = placeAt(e);
    const inFrame =
      place.column >= frame.column &&
      place.column < frame.column + frame.columns &&
      place.row >= frame.row &&
      place.row < frame.row + frame.rows;
    let start = { column: frame.column, row: frame.row };
    if (!inFrame) {
      const size = bank ?? { columns: columns.size, rows: pads.size };
      const columnCount = bank ? tracks.length : trackPlaces(tracks.length);
      start = {
        column: windowStartCentering(place.column, size.columns, columnCount),
        row: windowStartCentering(place.row, size.rows, rows),
      };
      moveFrame(start.column, start.row);
    }
    drag.current = { x: e.clientX, y: e.clientY, ...start };
  };

  const onPointerMove = (e: PointerEvent<HTMLDivElement>) => {
    const from = drag.current;
    if (!from) return;
    const column = from.column + Math.round((e.clientX - from.x) / pitchX);
    const row = from.row + Math.round((e.clientY - from.y) / pitchY);
    moveFrame(column, row);
  };

  const endDrag = () => {
    drag.current = null;
  };

  // Only the visible cells, with those cut at the edges.
  const firstColumn = Math.floor(across.offset / pitchX);
  const lastColumn = Math.min(tracks.length, Math.ceil((across.offset + across.length) / pitchX));
  const firstRow = Math.floor(upright.offset / pitchY);
  const lastRow = Math.min(rows, Math.ceil((upright.offset + upright.length) / pitchY));

  // The frame lies in the gaps and is cut where the box ends.
  const frameBox = (first: number, count: number, axis: typeof across) => {
    const pitch = axis.cell + axis.gap;
    const from = Math.max(-axis.gap, first * pitch - axis.offset - axis.gap);
    const to = Math.min(axis.length + axis.gap, (first + count) * pitch - axis.offset);
    return { from, size: to - from };
  };
  const frameX = frameBox(frame.column, frame.columns, across);
  const frameY = frameBox(frame.row, frame.rows, upright);

  return (
    <div
      className="perform-mini-grid"
      aria-label="Mini grid"
      style={{
        width: across.length,
        height: upright.length,
        // Whole pixels, or the lines would blur.
        left: Math.floor((CORNER_W - across.length) / 2),
        top: Math.floor((CORNER_H - upright.length) / 2),
      }}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={endDrag}
      onPointerCancel={endDrag}
    >
      <div className="perform-mini-grid-cells">
        {tracks.slice(firstColumn, lastColumn).map((track, i) => {
          const column = firstColumn + i;
          const group = groups.find((item) => item.id === track.groupId);
          if (!group) return null;
          return Array.from({ length: lastRow - firstRow }, (_, j) => {
            const row = firstRow + j;
            const clip = track.performClips[row] ?? null;
            const state = !clip
              ? 'empty'
              : playingPlaces.has(`${track.id}/${row}`)
                ? 'playing'
                : 'clip';
            return (
              <MiniGridCell
                key={`${track.id}/${row}`}
                state={state}
                label={`${group.name} · ${cueNames[row] ?? row + 1}`}
                style={{
                  left: column * pitchX - across.offset,
                  top: row * pitchY - upright.offset,
                  width: across.cell,
                  height: upright.cell,
                  ['--track-color' as string]: accentColorCss(group.color),
                }}
              />
            );
          });
        })}
      </div>
      {frame.columns > 0 && frame.rows > 0 ? (
        <BankFrameOutline
          left={frameX.from}
          top={frameY.from}
          width={frameX.size}
          height={frameY.size}
        />
      ) : null}
    </div>
  );
}

function MiniGridCell({
  state,
  label,
  style,
}: {
  state: 'empty' | 'clip' | 'playing';
  label: string;
  style: CSSProperties;
}) {
  const tooltip = useHoverTooltip(true);
  return (
    <>
      <span
        className="perform-mini-grid-cell"
        data-state={state}
        style={style}
        {...tooltip.handlers}
      />
      {tooltip.anchor ? <Tooltip anchor={tooltip.anchor} text={label} /> : null}
    </>
  );
}
