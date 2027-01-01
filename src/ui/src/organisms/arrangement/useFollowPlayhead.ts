import { useCallback, useEffect, useRef, type RefObject } from 'react';
import { flushSync } from 'react-dom';
import { onPixel } from '../../lib/onPixel';
import { RIGHT_COLUMN_W } from '../../lib/rowGeometry';
import { useLiveStoreApi } from '../../state/connectedStores';
import { useUiStore } from '../../state/uiStore';

/**
 * Keeps the playhead in the middle of the view while the transport runs. Follows every live frame without
 * rendering, so strip, playhead and lanes move together. Scrubbing by hand does not count.
 *
 * `noticeScroll` gets every scroll; one by hand suspends following until the next Play. `letGo` must be
 * called before a zoom or a jump, so it does not count as a scroll by hand. A zoom then calls
 * `keepInMiddle`, or the next frame would pull the view back from where the zoom left it.
 */
export function useFollowPlayhead(
  scrollRef: RefObject<HTMLDivElement | null>,
  beatPx: number,
  growTimeline: (missingBeats: number) => void,
) {
  const follows = useUiStore((s) => s.followPlayhead && !s.followSuspended);
  const live = useLiveStoreApi();
  /** Where this last scrolled to. Any other position means a scroll by hand. */
  const scrolledTo = useRef<number | null>(null);

  /** Returns false when nothing is followed right now. */
  const keepInMiddle = useCallback(
    (el: HTMLDivElement, atBeatPx: number): boolean => {
      const { followPlayhead, followSuspended } = useUiStore.getState();
      const { playing, playhead } = live.getState();
      if (!followPlayhead || followSuspended || !playing) return false;
      const viewWidth = el.clientWidth - RIGHT_COLUMN_W;
      const left = Math.max(0, onPixel(playhead * atBeatPx) - onPixel(viewWidth / 2));
      // The browser gives the position back slightly off.
      if (scrolledTo.current !== null && Math.abs(left - scrolledTo.current) < 0.1) return true;
      // The timeline grows first, so the playhead can stay in the middle.
      const short = left + el.clientWidth - el.scrollWidth;
      if (short > 0) flushSync(() => growTimeline(Math.ceil(short / atBeatPx)));
      el.scrollLeft = left;
      scrolledTo.current = el.scrollLeft;
      el.dispatchEvent(new Event('scroll'));
      return true;
    },
    [live, growTimeline],
  );

  useEffect(() => {
    if (!follows) return;
    const unsubscribe = live.subscribe(() => {
      const el = scrollRef.current;
      if (el && !keepInMiddle(el, beatPx)) scrolledTo.current = null;
    });
    return () => {
      scrolledTo.current = null;
      unsubscribe();
    };
  }, [follows, live, beatPx, scrollRef, keepInMiddle]);

  const letGo = useCallback(() => {
    scrolledTo.current = null;
  }, []);
  const noticeScroll = (el: HTMLDivElement) => {
    if (scrolledTo.current === null) return;
    // If the timeline got shorter, the browser itself moves the view to its end.
    const end = el.scrollWidth - el.clientWidth;
    if (Math.abs(el.scrollLeft - Math.min(scrolledTo.current, end)) <= 1) return;
    letGo();
    useUiStore.getState().suspendFollow();
  };
  return { letGo, noticeScroll, keepInMiddle };
}
