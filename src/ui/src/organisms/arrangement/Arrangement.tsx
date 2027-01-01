import { useMemo, useRef } from 'react';
import { useDraggedSourceType } from '../../hooks/useDraggedSourceType';
import { useElementSize } from '../../hooks/useElementSize';
import { cx } from '../../lib/cx';
import {
  RIGHT_COLUMN_W,
  ROW_H,
  SCROLLBAR_W,
  TOP_ROW_H,
  UNFOLDED_ROWS,
} from '../../lib/rowGeometry';
import { siblingNumbers } from '../../lib/siblingNames';
import { beatPxFromZoom } from '../../lib/viewZoom';
import type { Group, Track } from '../../protocol/wireTypes';
import { groupSourceType } from '../../show/clipContent';
import { byGroupType, isSceneGroup } from '../../show/groupTypes';
import { groupSilenced } from '../../show/liveControls';
import { barAt, beatAt } from '../../show/tempoMap';
import { clipEnd } from '../../show/trackClips';
import { useEngineStore, useGroupsBlendedOut } from '../../state/connectedStores';
import { groupIdOf } from '../../state/selection';
import { useUiStore } from '../../state/uiStore';
import {
  useActiveProgram,
  useActiveTempoMap,
  useAllGroups,
  useSelection,
} from '../../state/useShowViews';
import { GhostTrack } from '../track/GhostTrack';
import { useSelectNothingOnEmpty } from '../track/useSelectNothingOnEmpty';
import { ArrangementKeys } from './ArrangementKeys';
import { ClipLane } from './ClipLane';
import { GhostLane } from './GhostLane';
import { PlayheadLine } from './PlayheadLine';
import { TimelineScrollbar } from './TimelineScrollbar';
import { TimeStrip } from './TimeStrip';
import { TrackHeader, type TrackDropKind } from './TrackHeader';
import { UprightScrollbar } from './UprightScrollbar';
import { useFollowPlayhead } from './useFollowPlayhead';
import { usePlayheadScrub } from './usePlayheadScrub';
import { MIN_TIMELINE_BEATS, useTimelineLength } from './useTimelineLength';
import { REVEAL_LEAD, useRememberedPlace, useRevealedClip } from './useTimelinePlace';
import { useTimelineZoom, type BeatSpan } from './useTimelineZoom';

interface TrackOfGroup {
  track: Track;
  group: Group;
}

/** The timeline itself has no stored length. */
const lastClipEnd = (tracks: readonly Track[]) =>
  Math.max(0, ...tracks.flatMap((track) => track.arrangementClips.map(clipEnd)));

/** With a little room on each side. Null when no track has the clip. */
function clipSpan(tracks: readonly Track[], clipId: string): BeatSpan | null {
  const placed = tracks
    .flatMap((track) => track.arrangementClips)
    .find((item) => item.clip.id === clipId);
  if (!placed) return null;
  const room = placed.clip.length * REVEAL_LEAD;
  return { first: Math.max(0, placed.start - room), last: clipEnd(placed) + room };
}

/** A click on these elements clears the selection; the lanes do it themselves (`ClipLane`). */
const EMPTY_SPACE = [
  '.arrangement-top',
  '.arrangement-corner',
  '.arrangement-corner-rest',
  '.arrangement-body',
  '.arrangement-scroll',
  '.arrangement-inner',
  '.arrangement-timeline',
  '.track-list-timeline',
  '.track-block-timeline',
  '.arrangement-gutter',
  '.track-list-gutter',
  '.track-block-gutter',
].join(', ');

/** The timeline grows when fewer beats than this are left to scroll. */
const GROW_WITHIN_BEATS = 8;

/**
 * The timeline of the active program: time strip, lanes, the ghost track, the track heads on the right and
 * the playhead. The lanes are as wide as the track window of Perform, so the heads stand on the same pixels
 * as the right column there and the master strip below.
 */
export function Arrangement({ columnsWidth }: { columnsWidth: number }) {
  const rootRef = useRef<HTMLElement>(null);
  const scrollRef = useRef<HTMLDivElement>(null);
  const stripShiftRef = useRef<HTMLDivElement>(null);

  const program = useActiveProgram();
  const { tracks } = program;
  const map = useActiveTempoMap();
  const groups = useAllGroups();
  const selection = useSelection();
  const selectedGroupId = groupIdOf(selection);
  const selectedClipId = selection?.kind === 'clip' ? selection.clipId : null;
  const blendedOut = useGroupsBlendedOut();
  const unfoldedTrackIds = useUiStore((s) => s.unfoldedTrackIds);
  const unfoldedTrackRows = useUiStore((s) => s.unfoldedTrackRows);
  const audioPeaks = useEngineStore((s) => s.audioPeaks);
  const audioSeconds = useEngineStore((s) => s.audioDurationSeconds ?? 0);
  const dragged = useDraggedSourceType();
  const emptyClick = useSelectNothingOnEmpty((target) => target.matches(EMPTY_SPACE));

  const beatPx = beatPxFromZoom(useUiStore((s) => s.arrangementZoomPct));
  // The audio is in seconds, so its end depends on the tempo map.
  const audioEnd = audioSeconds > 0 ? beatAt(map, program.audioOffsetMs / 1000 + audioSeconds) : 0;
  const contentBeats = Math.max(lastClipEnd(tracks), audioEnd);
  const timeline = useTimelineLength(program.id, contentBeats);
  // The lanes and the grid always reach the right edge of the view, but only the content and its pad scroll.
  const viewWidth = Math.max(0, useElementSize(scrollRef).width - RIGHT_COLUMN_W);
  const width = Math.max(timeline.beats * beatPx, viewWidth);

  const follow = useFollowPlayhead(scrollRef, beatPx, timeline.grow);
  useRememberedPlace(scrollRef, program.id, follow.letGo);
  useRevealedClip(scrollRef, tracks);
  const { showBeats, showWhole } = useTimelineZoom({
    rootRef,
    scrollRef,
    viewWidth,
    letFollowGo: follow.letGo,
    keepInMiddle: follow.keepInMiddle,
    // Clips and program audio, plus one bar.
    wholeSpan: () => ({
      first: 0,
      last: contentBeats > 0 ? contentBeats + barAt(map, contentBeats).length : MIN_TIMELINE_BEATS,
    }),
    selectedClipSpan: () => (selectedClipId === null ? null : clipSpan(tracks, selectedClipId)),
  });
  const scrub = usePlayheadScrub(scrollRef, beatPx);

  const onScroll = () => {
    const el = scrollRef.current;
    if (!el) return;
    // The time strip lies outside of the scrolling lanes and follows by transform. Set directly, so a scroll
    // renders no component.
    if (stripShiftRef.current) {
      stripShiftRef.current.style.transform = `translateX(${-el.scrollLeft}px)`;
    }
    follow.noticeScroll(el);
    // A timeline that fits the view does not scroll sideways, so scrolling down must not make it grow.
    const travel = el.scrollWidth - el.clientWidth;
    if (travel > 0 && travel - el.scrollLeft < beatPx * GROW_WITHIN_BEATS) timeline.grow();
  };

  // A track has the name of its group.
  const nameNumbers = useMemo(() => siblingNumbers(groups, byGroupType), [groups]);
  const anySolo = groups.some((group) => group.soloed);
  const tracksOfGroups: TrackOfGroup[] = tracks.flatMap((track) => {
    const group = groups.find((item) => item.id === track.groupId);
    return group ? [{ track, group }] : [];
  });
  // The divider lies on the upper edge of the first Scene track.
  const firstSceneTrackId = tracksOfGroups.find(({ group }) => isSceneGroup(group))?.track.id;
  const unfoldedRows = (trackId: string) =>
    unfoldedTrackIds.has(trackId) ? (unfoldedTrackRows[trackId] ?? UNFOLDED_ROWS.standard) : null;
  const dropKind = (group: Group): TrackDropKind =>
    dragged === null ? null : dragged === groupSourceType(group) ? 'takes' : 'refuses';

  return (
    <section
      ref={rootRef}
      className={cx('arrangement', scrub.scrubbing && 'scrubbing')}
      {...scrub.handlers}
      {...emptyClick}
    >
      {/* Outside of the track scroll, so the scrollbar does not cover it. */}
      <div className="arrangement-top" style={{ height: TOP_ROW_H }}>
        <div className="arrangement-strip-clip" style={{ width: columnsWidth }}>
          <div ref={stripShiftRef} className="arrangement-strip-shift" style={{ width }}>
            <TimeStrip
              program={program}
              map={map}
              peaks={audioPeaks}
              audioSeconds={audioSeconds}
              timelineWidth={width}
              beatPx={beatPx}
              scrollRef={scrollRef}
            />
          </div>
        </div>
        <ArrangementKeys trackIds={tracks.map((track) => track.id)} />
        <div className="arrangement-corner-rest" />
      </div>
      <div className="arrangement-body">
        {/* The scroll padding is the width of the sticky track heads. */}
        <div
          className="arrangement-scroll"
          ref={scrollRef}
          onScroll={onScroll}
          style={{
            width: columnsWidth + RIGHT_COLUMN_W,
            scrollPaddingRight: RIGHT_COLUMN_W,
          }}
        >
          <div className="arrangement-inner" style={{ width: width + RIGHT_COLUMN_W }}>
            <div className="arrangement-timeline" style={{ width }}>
              <div className="track-list-timeline">
                {tracksOfGroups.map(({ track, group }) => (
                  <div
                    key={track.id}
                    className={cx(
                      'track-block-timeline',
                      track.id === firstSceneTrackId && 'is-first-scene',
                    )}
                  >
                    <ClipLane
                      trackId={track.id}
                      clips={track.arrangementClips}
                      group={group}
                      unfoldedRows={unfoldedRows(track.id)}
                      silent={groupSilenced(group, anySolo) || blendedOut.includes(track.groupId)}
                      width={width}
                      beatPx={beatPx}
                      map={map}
                      selectedClipId={selectedClipId}
                    />
                  </div>
                ))}
              </div>
              <GhostLane width={width} beatPx={beatPx} map={map} />
            </div>
            {/* Opaque, so the timeline never shows through. */}
            <div className="arrangement-gutter" style={{ width: RIGHT_COLUMN_W }}>
              <div className="track-list-gutter">
                {tracksOfGroups.map(({ track, group }) => (
                  <div
                    key={track.id}
                    className={cx(
                      'track-block-gutter',
                      track.id === firstSceneTrackId && 'is-first-scene',
                    )}
                  >
                    <TrackHeader
                      track={track}
                      group={group}
                      nameNumber={nameNumbers.get(group.id)}
                      selected={selectedGroupId === group.id}
                      unfoldedRows={unfoldedRows(track.id)}
                      drop={dropKind(group)}
                    />
                  </div>
                ))}
              </div>
              <GhostTrack className="arrangement-ghost-head" style={{ height: ROW_H }} />
            </div>
          </div>
        </div>
        <UprightScrollbar scrollRef={scrollRef} />
      </div>
      {/* Stays empty under the heads. */}
      <div className="arrangement-across-bar" style={{ height: SCROLLBAR_W }}>
        <TimelineScrollbar
          scrollRef={scrollRef}
          width={columnsWidth}
          beatPx={beatPx}
          length={width / beatPx}
          onShow={showBeats}
          onShowWhole={showWhole}
        />
      </div>
      <PlayheadLine scrollRef={scrollRef} width={columnsWidth} beatPx={beatPx} />
    </section>
  );
}
