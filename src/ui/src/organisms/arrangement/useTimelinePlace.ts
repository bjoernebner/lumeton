import { useEffect, useLayoutEffect, type RefObject } from 'react';
import { RIGHT_COLUMN_W } from '../../lib/rowGeometry';
import { beatPxFromZoom } from '../../lib/viewZoom';
import type { Track } from '../../protocol/wireTypes';
import { useEngineStore } from '../../state/connectedStores';
import { useUiStore } from '../../state/uiStore';

/** The distance from the left edge, as a share of the width. */
export const REVEAL_LEAD = 0.1;

/** The current zoom, for an effect that outlives a zoom. */
const shownBeatPx = () => beatPxFromZoom(useUiStore.getState().arrangementZoomPct);

/**
 * Restores the scroll position of the program. Another program starts at its beginning with the same tracks
 * in view, another show at the top.
 */
export function useRememberedPlace(
  scrollRef: RefObject<HTMLDivElement | null>,
  programId: string,
  letFollowGo: () => void,
) {
  const showId = useEngineStore((s) => s.show.id);
  useLayoutEffect(() => {
    const el = scrollRef.current;
    if (!el) return;
    const left = useUiStore.getState().arrangementView;
    const sameShow = left?.showId === showId;
    letFollowGo();
    el.scrollLeft = sameShow && left.programId === programId ? left.firstBeat * shownBeatPx() : 0;
    el.scrollTop = sameShow ? left.scrollTop : 0;
    el.dispatchEvent(new Event('scroll'));
    return () =>
      useUiStore.getState().leaveArrangement({
        showId,
        programId,
        firstBeat: el.scrollLeft / shownBeatPx(),
        timelineBeats: (el.scrollWidth - RIGHT_COLUMN_W) / shownBeatPx(),
        scrollTop: el.scrollTop,
      });
  }, [showId, programId, scrollRef, letFollowGo]);
}

/**
 * Scrolls to a clip opened from a list, even after a switch of the program. This counts as a scroll by hand,
 * so following stops.
 */
export function useRevealedClip(
  scrollRef: RefObject<HTMLDivElement | null>,
  tracks: readonly Track[],
) {
  const clipId = useUiStore((s) => s.revealedClipId);
  const revealClip = useUiStore((s) => s.revealClip);
  useEffect(() => {
    const el = scrollRef.current;
    if (clipId === null || !el) return;
    const block = el.querySelector(`[data-clip-id="${CSS.escape(clipId)}"]`);
    if (!block) return;
    revealClip(null);
    const view = el.getBoundingClientRect();
    const box = block.getBoundingClientRect();
    const left = box.left - view.left + el.scrollLeft;
    const top = box.top - view.top + el.scrollTop;
    const viewWidth = el.clientWidth - RIGHT_COLUMN_W;
    if (left < el.scrollLeft || left + box.width > el.scrollLeft + viewWidth) {
      el.scrollLeft = Math.max(0, left - viewWidth * REVEAL_LEAD);
    }
    if (top < el.scrollTop || top + box.height > el.scrollTop + el.clientHeight) {
      el.scrollTop = Math.max(0, top - el.clientHeight / 3);
    }
  }, [clipId, revealClip, tracks, scrollRef]);
}
