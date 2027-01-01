import { useCallback, useState } from 'react';
import { useEngineStore, useLiveStore } from '../../state/connectedStores';
import { useUiStore } from '../../state/uiStore';

/** Empty room after the content or the playhead. */
const PAD_BEATS = 32;
/** The minimum length, also what the zoom shows for an empty program. */
export const MIN_TIMELINE_BEATS = 64;
const GROW_BEATS = 32;

/**
 * The length in beats: the content or the playhead with a pad, plus the room added by scrolling (`grow`).
 * Another program starts without that room.
 */
export function useTimelineLength(
  programId: string,
  contentBeats: number,
): { beats: number; grow: (missingBeats?: number) => void } {
  const showId = useEngineStore((s) => s.show.id);
  const contentLength = Math.max(MIN_TIMELINE_BEATS, contentBeats + PAD_BEATS);
  // Only changes once the playhead is past the content, so idle frames do not render.
  const playedLength = useLiveStore((s) => Math.max(contentLength, s.playhead + PAD_BEATS));
  const [room, setRoom] = useState(() => {
    const left = useUiStore.getState().arrangementView;
    if (left?.showId !== showId || left.programId !== programId) return 0;
    return Math.max(0, left.timelineBeats - contentLength);
  });
  const [roomOf, setRoomOf] = useState(programId);
  if (programId !== roomOf) {
    setRoomOf(programId);
    setRoom(0);
  }
  const grow = useCallback(
    (missingBeats = 0) => setRoom((beats) => beats + missingBeats + GROW_BEATS),
    [],
  );
  return { beats: playedLength + room, grow };
}
