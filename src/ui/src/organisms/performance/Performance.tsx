import { useEffect, useMemo, useRef, useState, type CSSProperties } from 'react';
import { BankFrameOutline } from '../../atoms/BankFrameOutline';
import { PagingScrollbar } from '../../atoms/PagingScrollbar';
import {
  lastWindowStart,
  windowStartShowing,
  windowStartShowingSpan,
} from '../../lib/movingWindow';
import { cx } from '../../lib/cx';
import { ROW_H, SCROLLBAR_W, TOP_ROW_H } from '../../lib/rowGeometry';
import { segmentBarBeats } from '../../show/tempoMap';
import { siblingNumbers } from '../../lib/siblingNames';
import { byGroupType, isSceneGroup } from '../../show/groupTypes';
import { useElementSize } from '../../hooks/useElementSize';
import { useWheelSteps } from '../../hooks/useWheelSteps';
import { canInsertPerformRow } from '../../show/trackClips';
import { groupSilenced } from '../../show/liveControls';
import {
  useActiveProgram,
  useActiveTempoMap,
  useAllGroups,
  useSelection,
} from '../../state/useShowViews';
import { commands } from '../../state/commands';
import { useEngineStore, useLiveStore } from '../../state/connectedStores';
import { trackPlaces } from '../../state/uiLayout';
import { groupIdOf } from '../../state/selection';
import { useUiStore } from '../../state/uiStore';
import { PerformColumn } from './PerformColumn';
import { MiniGrid } from './MiniGrid';
import { PerformCues } from './PerformCues';
import { padsHeight } from './layout';
import {
  columnWidth,
  emptyPlaces,
  padWindow,
  placeStyle,
  spanInPadWindow,
  spanInTrackWindow,
  windowFollowsFocus,
  type TrackWindow,
} from './performGeometry';
import { useDraggedSourceType } from '../../hooks/useDraggedSourceType';
import { GhostTrack } from '../track/GhostTrack';
import { useSelectNothingOnEmpty } from '../track/useSelectNothingOnEmpty';

/**
 * A click on these elements clears the selection. An empty pad is not among them, because it can be selected
 * for pasting.
 */
const EMPTY_SPACE = [
  '.performance-view',
  '.performance-rows',
  '.performance-work',
  '.performance-columns',
  '.perform-column',
  '.perform-column-pads',
  '.perform-pad-window',
  '.perform-pad-list',
  '.perform-create-block',
  '.perform-column .perform-create-row',
  '.perform-cues',
  '.perform-cues-head',
  '.perform-cues-keys',
  '.performance-upright-column',
  '.perform-ghost-place',
  '.perform-empty-column',
  '.perform-empty-column *',
].join(', ');

/**
 * The pads of the active program: a column per track, the ghost track and the cues. Tracks and rows page by
 * whole places. While a controller is connected a frame shows its bank, and the view follows when the bank
 * moves. Paging the view never moves the bank.
 */
export function Performance({ columns }: { columns: TrackWindow }) {
  const program = useActiveProgram();
  const map = useActiveTempoMap();
  const groups = useAllGroups();
  const catalog = useEngineStore((s) => s.catalog);
  const selection = useSelection();
  const selectedGroupId = groupIdOf(selection);
  const selectedClip = selection?.kind === 'clip' ? selection : null;
  const select = useUiStore((s) => s.select);
  const emptyClick = useSelectNothingOnEmpty((target) => target.matches(EMPTY_SPACE));
  const dragType = useDraggedSourceType();
  const setTrackStart = useUiStore((s) => s.setTrackWindowStart);
  const padStart = useUiStore((s) => s.padWindowStart);
  const setPadStart = useUiStore((s) => s.setPadWindowStart);
  // The create row adds an empty row to the view; the show does not store it.
  const [leastRows, setLeastRows] = useState(0);
  const rowsRef = useRef<HTMLDivElement>(null);
  // The clip the view last moved to, so the user can page away from it.
  const followedClip = useRef<string | null>(null);
  const bank = useLiveStore((s) => s.bank);
  // The bank the view last moved to, so the user can page away from it.
  const followedBank = useRef<string | null>(null);
  const rowsBox = useElementSize(rowsRef);

  const tracks = program.tracks;
  const nameNumbers = useMemo(() => siblingNumbers(groups, byGroupType), [groups]);
  const anySolo = groups.some((group) => group.soloed);
  // The divider lies on the left edge of the first Scene column.
  const firstSceneGroupId = groups.find(isSceneGroup)?.id;

  const columnW = columns.columnW;
  const tracksPage = columns.lastStart > 0;

  const maxPerformRows = catalog.program.maxPerformRows;
  const usedRows = Math.max(program.cueNames.length, ...tracks.map((t) => t.performClips.length));
  const rows = Math.min(maxPerformRows, Math.max(leastRows, usedRows));
  const pads = padWindow(rowsBox.height, rows, padStart);
  const canAddRow = rows < maxPerformRows;
  useWheelSteps(
    rowsRef,
    { start: pads.start, lastStart: lastWindowStart(pads.size, rows), setStart: setPadStart },
    { start: columns.start, lastStart: columns.lastStart, setStart: setTrackStart },
  );

  // Moves the view to a clip that was selected outside of it, once the clip is in the show, and again when
  // the view gets smaller. For a clip of another program the tracks move too.
  useEffect(() => {
    const clipId = selectedClip?.clipId ?? null;
    const followed = clipId === null ? null : `${clipId}@${pads.size}`;
    if (followed === followedClip.current) return;
    const track = tracks.find((item) => item.id === selectedClip?.trackId);
    const row = track ? track.performClips.findIndex((placed) => placed?.clip.id === clipId) : -1;
    if (clipId !== null && row < 0) return;
    followedClip.current = followed;
    if (!track || row < 0) return;
    const start = windowStartShowing(pads.start, pads.size, row);
    if (start !== pads.start) setPadStart(start);
    const columnStart = windowStartShowing(columns.start, columns.size, tracks.indexOf(track));
    if (columnStart !== columns.start) setTrackStart(columnStart);
  }, [
    selectedClip,
    tracks,
    pads.start,
    pads.size,
    setPadStart,
    columns.start,
    columns.size,
    setTrackStart,
  ]);

  // Moves the view to the bank of the controller when it moves.
  useEffect(() => {
    const followed = bank ? `${bank.column}/${bank.row}/${bank.columns}/${bank.rows}` : null;
    if (followed === followedBank.current) return;
    followedBank.current = followed;
    if (!bank) return;
    const columnStart = windowStartShowingSpan(
      columns.start,
      columns.size,
      bank.column,
      bank.columns,
    );
    if (columnStart !== columns.start) setTrackStart(columnStart);
    const rowStart = windowStartShowingSpan(pads.start, pads.size, bank.row, bank.rows);
    if (rowStart !== pads.start) setPadStart(rowStart);
  }, [bank, columns.start, columns.size, pads.start, pads.size, setTrackStart, setPadStart]);

  const selectPad = (trackId: string, clipId: string) => select({ kind: 'clip', trackId, clipId });
  const bankColumns = bank ? spanInTrackWindow(columns, bank.column, bank.columns) : null;
  const bankRows = bank ? spanInPadWindow(pads, bank.row, bank.rows) : null;

  return (
    <div className="performance-view" aria-label="Performance" {...emptyClick}>
      <div className="performance-rows" ref={rowsRef}>
        <div className="performance-work" style={{ width: columns.width }}>
          <div
            className="performance-columns"
            style={{
              minHeight: padsHeight(pads.size),
              transform: `translateX(${-columns.start * columnW}px)`,
            }}
            onFocus={windowFollowsFocus(columns, setTrackStart)}
          >
            {tracks.map((track, index) => {
              const group = groups.find((item) => item.id === track.groupId);
              if (!group) return null;
              return (
                <PerformColumn
                  key={track.id}
                  track={track}
                  group={group}
                  firstScene={group.id === firstSceneGroupId}
                  nameNumber={nameNumbers.get(group.id)}
                  width={columnWidth(columns, index - columns.start)}
                  rows={rows}
                  padWindow={pads}
                  createRow={canAddRow}
                  selected={selectedGroupId === group.id}
                  silenced={groupSilenced(group, anySolo)}
                  selectedClipId={selectedClip?.clipId ?? null}
                  dragType={dragType}
                  onPadLaunch={(row, flash) => commands.launchPerformRow(track.id, row, flash)}
                  onPadRelease={(row) => commands.releasePerformRow(track.id, row)}
                  onPadSelect={(clipId) => selectPad(track.id, clipId)}
                  onEmptyOpen={(row) => {
                    // Other groups get their clips from a dragged effect.
                    if (!isSceneGroup(group)) return;
                    const clipId = commands.addPerformClip(track.id, row, { scene: {} });
                    if (clipId) selectPad(track.id, clipId);
                  }}
                />
              );
            })}
            <div
              className="perform-ghost-place"
              style={placeStyle(columns, tracks.length - columns.start)}
            >
              <GhostTrack
                className="perform-ghost-column"
                style={{ height: TOP_ROW_H + pads.size * ROW_H }}
                onContentDrop={(content, e) => {
                  // Below the last row it is the next one.
                  const top = e.currentTarget.getBoundingClientRect().top + TOP_ROW_H;
                  const row = pads.start + Math.max(0, Math.floor((e.clientY - top) / ROW_H));
                  const place = { row: Math.min(row, rows, maxPerformRows - 1) };
                  // A pad has no place in the program, so its bar comes from the first meter.
                  commands.addGroupWithClip(content, place, segmentBarBeats(map[0]));
                }}
              />
            </div>
            {emptyPlaces(columns, tracks.length).map((place) => (
              <EmptyColumn key={place} style={placeStyle(columns, place)} rows={pads.size} />
            ))}
          </div>
          {bankColumns && bankRows ? (
            <BankFrameOutline
              left={bankColumns.left}
              top={TOP_ROW_H + bankRows.top * ROW_H}
              width={bankColumns.width}
              height={bankRows.rows * ROW_H}
            />
          ) : null}
        </div>
        <PerformCues
          corner={
            <MiniGrid
              tracks={tracks}
              groups={groups}
              rows={rows}
              columns={columns}
              pads={pads}
              bank={bank}
              cueNames={program.cueNames}
            />
          }
          padWindow={pads}
          rows={rows}
          cueNames={program.cueNames}
          usedRows={usedRows}
          onDeleteRow={(row) => {
            if (row < usedRows) commands.deletePerformRow(row);
            setLeastRows(Math.max(0, rows - 1));
          }}
          rowHasClip={(row) => tracks.some((track) => track.performClips[row])}
          canInsertRow={(row) => canInsertPerformRow(program, row, maxPerformRows)}
          onAddRow={
            canAddRow
              ? () => {
                  setLeastRows(rows + 1);
                  setPadStart(windowStartShowing(pads.start, pads.size, rows));
                }
              : null
          }
        />
        <div className={cx('performance-upright-column', rows > pads.size && 'is-needed')}>
          <div style={{ height: TOP_ROW_H }} />
          <PagingScrollbar
            orientation="upright"
            start={pads.start}
            size={pads.size}
            count={rows}
            placePx={ROW_H}
            ariaLabel="Pad rows in view"
            onMove={setPadStart}
          />
        </div>
      </div>
      <div className="performance-across-bar" style={{ height: SCROLLBAR_W }}>
        <div className="performance-across-track" style={{ width: columns.width }}>
          {tracksPage ? (
            <PagingScrollbar
              orientation="across"
              start={columns.start}
              size={columns.size}
              count={trackPlaces(tracks.length)}
              placePx={columnW}
              ariaLabel="Tracks in view"
              onMove={setTrackStart}
            />
          ) : null}
          {tracksPage && bank ? (
            <BankFrameOutline
              left={(bank.column / trackPlaces(tracks.length)) * columns.size * columnW}
              top={0}
              width={(bank.columns / trackPlaces(tracks.length)) * columns.size * columnW}
              height={SCROLLBAR_W}
            />
          ) : null}
        </div>
        <span />
      </div>
    </div>
  );
}

/** A place without a track. It carries on the lines of the rows. */
function EmptyColumn({ style, rows }: { style: CSSProperties; rows: number }) {
  return (
    <div className="perform-empty-column" style={style} aria-hidden>
      <div className="perform-empty-head" style={{ height: TOP_ROW_H }}>
        <span className="perform-empty-slab" />
      </div>
      <div className="perform-empty-rows" style={{ height: rows * ROW_H }} />
    </div>
  );
}
