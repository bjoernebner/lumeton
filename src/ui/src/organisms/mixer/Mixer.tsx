import { useMemo, useRef, useState, type KeyboardEvent, type PointerEvent } from 'react';
import { BankFrameOutline } from '../../atoms/BankFrameOutline';
import { useDraggedSourceType } from '../../hooks/useDraggedSourceType';
import { barsOn, segmentBarBeats } from '../../show/tempoMap';
import { useWheelSteps } from '../../hooks/useWheelSteps';
import { cx } from '../../lib/cx';
import { RIGHT_COLUMN_W } from '../../lib/rowGeometry';
import { siblingNumbers } from '../../lib/siblingNames';
import { byGroupType, isSceneGroup } from '../../show/groupTypes';
import { commands } from '../../state/commands';
import { DROPPED_CLIP_BARS } from '../../state/commands/clips';
import { useLiveStore } from '../../state/connectedStores';
import { groupIdOf } from '../../state/selection';
import { useUiStore } from '../../state/uiStore';
import {
  useActiveProgram,
  useActiveTempoMap,
  useAllGroups,
  useSelection,
} from '../../state/useShowViews';
import {
  columnWidth,
  emptyPlaces,
  placeStyle,
  spanInTrackWindow,
  type ProgramView,
  type TrackWindow,
} from '../performance/performGeometry';
import { GhostTrack } from '../track/GhostTrack';
import { useSelectNothingOnEmpty } from '../track/useSelectNothingOnEmpty';
import { MIXER_COMPACT_H, MIXER_FULL_H, mixerHeight } from './layout';
import { MasterStrip } from './MasterStrip';
import { MixerStrip } from './MixerStrip';

/** A click on anything else in the mixer clears the selection. */
const MIXER_CONTROLS = [
  'button',
  'input',
  '[role="slider"]',
  '[role="spinbutton"]',
  '.channel-fader',
  '.mixer-place.is-compact',
  '.mixer-head',
  '.ghost-track',
].join(', ');

/**
 * `rise` is the distance dragged up. The mixer switches after half of the difference between the two heights.
 */
function dragShowsFull(full: boolean, rise: number): boolean {
  const half = (MIXER_FULL_H - MIXER_COMPACT_H) / 2;
  return full ? rise > -half : rise > half;
}

/**
 * The mixer below Arrange, Perform and `monitor`: a strip per track of the track window, the ghost strip for
 * a new group and the master strip. Dragging the top edge or a double-click on it switches between full and
 * compact; there is no height in between. With `ghost` false there is no ghost strip.
 */
export function Mixer({
  view,
  columns,
  ghost = true,
}: {
  view: ProgramView;
  columns: TrackWindow;
  ghost?: boolean;
}) {
  const program = useActiveProgram();
  const groups = useAllGroups();
  const full = useUiStore((s) => s.mixerFull);
  const setFull = useUiStore((s) => s.setMixerFull);
  const setTrackStart = useUiStore((s) => s.setTrackWindowStart);
  const selectedGroupId = groupIdOf(useSelection());
  const stripsRef = useRef<HTMLDivElement>(null);
  // Null while the edge is not dragged.
  const [heldAt, setHeldAt] = useState<number | null>(null);
  // What the drag has switched to.
  const [draggedFull, setDraggedFull] = useState<boolean | null>(null);
  const dragType = useDraggedSourceType();
  const emptyClick = useSelectNothingOnEmpty((target) => target.closest(MIXER_CONTROLS) === null);
  const nameNumbers = useMemo(() => siblingNumbers(groups, byGroupType), [groups]);
  // The divider lies on the left edge of the first Scene strip.
  const firstSceneGroupId = groups.find(isSceneGroup)?.id;
  const bank = useLiveStore((s) => s.bank);
  const bankColumns = bank ? spanInTrackWindow(columns, bank.column, bank.columns) : null;
  useWheelSteps(stripsRef, null, {
    start: columns.start,
    lastStart: columns.lastStart,
    setStart: setTrackStart,
  });

  const showsFull = draggedFull ?? full;
  const shown = program.tracks.slice(columns.start, columns.start + columns.size);
  // The place after the last track.
  const ghostPlace = program.tracks.length - columns.start;
  const map = useActiveTempoMap();

  const holdEdge = (e: PointerEvent<HTMLDivElement>) => {
    if (e.button !== 0) return;
    e.preventDefault();
    e.currentTarget.setPointerCapture(e.pointerId);
    setHeldAt(e.clientY);
  };
  const dragEdge = (e: PointerEvent<HTMLDivElement>) => {
    if (heldAt === null) return;
    const shows = dragShowsFull(full, heldAt - e.clientY);
    if (shows !== showsFull) setDraggedFull(shows);
  };
  const letGoEdge = () => {
    if (draggedFull !== null) setFull(draggedFull);
    setHeldAt(null);
    setDraggedFull(null);
  };
  const keyEdge = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.key !== 'ArrowUp' && e.key !== 'ArrowDown') return;
    e.preventDefault();
    setFull(e.key === 'ArrowUp');
  };

  return (
    <section
      className={cx('mixer', showsFull ? 'is-full' : 'is-compact')}
      style={{ height: mixerHeight(showsFull) }}
      aria-label="Mixer"
    >
      <div
        className={cx('mixer-edge', heldAt !== null && 'is-dragged')}
        role="separator"
        tabIndex={0}
        aria-orientation="horizontal"
        aria-label={full ? 'Mixer full, drag down for compact' : 'Mixer compact, drag up for full'}
        onPointerDown={holdEdge}
        onPointerMove={dragEdge}
        onPointerUp={letGoEdge}
        onPointerCancel={letGoEdge}
        onDoubleClick={() => setFull(!full)}
        onKeyDown={keyEdge}
      />
      <div className="mixer-row" {...emptyClick}>
        <div className="mixer-strips" ref={stripsRef} style={{ width: columns.width }}>
          {shown.map((track, place) => {
            const group = groups.find((item) => item.id === track.groupId);
            if (!group) return null;
            return (
              <MixerStrip
                key={track.id}
                track={track}
                group={group}
                selected={selectedGroupId === group.id}
                firstScene={group.id === firstSceneGroupId}
                nameNumber={nameNumbers.get(group.id)}
                view={view}
                width={columnWidth(columns, place)}
                full={showsFull}
                dragType={dragType}
              />
            );
          })}
          {ghost && ghostPlace < columns.size ? (
            <GhostTrack
              className="mixer-ghost-strip"
              style={{ width: columnWidth(columns, ghostPlace) }}
              onContentDrop={(content) =>
                view === 'perform'
                  ? commands.addGroupWithClip(content, { row: 0 }, segmentBarBeats(map[0]))
                  : commands.addGroupWithClip(
                      content,
                      { start: 0 },
                      barsOn(map, 0, DROPPED_CLIP_BARS),
                    )
              }
            />
          ) : null}
          {[
            ...(!ghost && ghostPlace >= 0 && ghostPlace < columns.size ? [ghostPlace] : []),
            ...emptyPlaces(columns, program.tracks.length),
          ].map((place) => (
            <div
              key={place}
              className="mixer-strip mixer-empty-strip"
              style={placeStyle(columns, place)}
              aria-hidden
            >
              <div className="mixer-head">
                <span className="mixer-head-slab" />
              </div>
            </div>
          ))}
          {bankColumns ? (
            <BankFrameOutline
              left={bankColumns.left}
              top={0}
              width={bankColumns.width}
              height="100%"
            />
          ) : null}
        </div>
        <div className="mixer-master-column" style={{ width: RIGHT_COLUMN_W }}>
          <MasterStrip full={showsFull} />
        </div>
        <span className="mixer-upright-rest" aria-hidden />
      </div>
    </section>
  );
}
