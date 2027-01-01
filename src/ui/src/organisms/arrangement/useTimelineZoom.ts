import { useEffect, useEffectEvent, type RefObject } from 'react';
import { flushSync } from 'react-dom';
import { ShortcutLayer, isTypingTarget, useShortcut } from '../../keyboard/shortcuts';
import { isZoomWheel } from '../../lib/commandKey';
import { KEY_COMMANDS, ZOOM_KEYS, isKeyCommand, isZoomKey } from '../../lib/keyCommands';
import {
  ARRANGEMENT_ZOOM,
  beatPxFromZoom,
  clampZoomPct,
  steppedArrangementZoomPct,
  zoomPctFromBeatPx,
} from '../../lib/viewZoom';
import { useUiStore } from '../../state/uiStore';

const WHEEL_STEP = 1.1;

const zoomPctNow = () => useUiStore.getState().arrangementZoomPct;

/** In beats. */
export interface BeatSpan {
  first: number;
  last: number;
}

/**
 * The zoom of the timeline: Ctrl+wheel around the pointer, `+` and `-` in steps, `F` for the selected clip,
 * `Shift+Z` for the whole program. None of these counts as a scroll by hand (`letFollowGo`). While the view
 * follows the playhead, all of them zoom around it.
 */
export function useTimelineZoom({
  rootRef,
  scrollRef,
  viewWidth,
  letFollowGo,
  keepInMiddle,
  wholeSpan,
  selectedClipSpan,
}: {
  /** Where Ctrl+wheel zooms. */
  rootRef: RefObject<HTMLElement | null>;
  scrollRef: RefObject<HTMLDivElement | null>;
  /** Without the track heads. */
  viewWidth: number;
  letFollowGo: () => void;
  /** Returns false when the view does not follow the playhead. */
  keepInMiddle: (el: HTMLDivElement, beatPx: number) => boolean;
  wholeSpan: () => BeatSpan;
  /** Null without a selected clip. */
  selectedClipSpan: () => BeatSpan | null;
}) {
  /**
   * Zooms and scrolls in the same task. The browser would report the scroll one frame later, so it is
   * reported here to move time strip, playhead and waveform together with the lanes.
   */
  const zoomTo = (el: HTMLDivElement, pct: number, scrollLeftAt: (beatPx: number) => number) => {
    letFollowGo();
    flushSync(() => useUiStore.getState().setArrangementZoomPct(pct));
    const beatPx = beatPxFromZoom(pct);
    if (keepInMiddle(el, beatPx)) return;
    el.scrollLeft = scrollLeftAt(beatPx);
    el.dispatchEvent(new Event('scroll'));
  };

  /** Keeps the beat at `x` pixels from the left edge in place. */
  const zoomAround = (x: number, pct: number) => {
    const el = scrollRef.current;
    const nextPct = clampZoomPct(pct, ARRANGEMENT_ZOOM);
    if (!el || nextPct === zoomPctNow()) return;
    const beat = Math.max(0, (x + el.scrollLeft) / beatPxFromZoom(zoomPctNow()));
    zoomTo(el, nextPct, (beatPx) => Math.max(0, beat * beatPx - x));
  };

  /** At the zoom limit the end named by `keep` stays. */
  const showBeats = (first: number, last: number, keep: 'first' | 'last' = 'first') => {
    const el = scrollRef.current;
    if (!el || viewWidth <= 0) return;
    const wantedBeatPx = viewWidth / Math.max(1e-6, last - first);
    const pct = clampZoomPct(zoomPctFromBeatPx(wantedBeatPx), ARRANGEMENT_ZOOM);
    zoomTo(el, pct, (beatPx) => {
      const start = keep === 'last' ? last - viewWidth / beatPx : first;
      return Math.max(0, start) * beatPx;
    });
  };
  const showSpan = (span: BeatSpan | null) => {
    if (span) showBeats(span.first, span.last);
  };

  const onWheel = useEffectEvent((e: WheelEvent) => {
    const el = scrollRef.current;
    if (!el || !isZoomWheel(e)) return;
    e.preventDefault();
    const factor = e.deltaY < 0 ? WHEEL_STEP : 1 / WHEEL_STEP;
    zoomAround(e.clientX - el.getBoundingClientRect().left, zoomPctNow() * factor);
  });
  useEffect(() => {
    const root = rootRef.current;
    if (!root) return;
    const listener = (e: WheelEvent) => onWheel(e);
    // Not passive, or the page itself would zoom.
    root.addEventListener('wheel', listener, { passive: false });
    return () => root.removeEventListener('wheel', listener);
  }, [rootRef]);

  useShortcut(ShortcutLayer.center, (e) => {
    if (isTypingTarget(e.target)) return false;
    if (isZoomKey(e, ZOOM_KEYS.zoomIn)) zoomAround(0, steppedArrangementZoomPct(zoomPctNow(), 1));
    else if (isZoomKey(e, ZOOM_KEYS.zoomOut))
      zoomAround(0, steppedArrangementZoomPct(zoomPctNow(), -1));
    else if (isKeyCommand(e, KEY_COMMANDS.frameSelection)) showSpan(selectedClipSpan());
    else if (isZoomKey(e, ZOOM_KEYS.showWhole)) showSpan(wholeSpan());
    else return false;
    return true;
  });

  return { showBeats, showWhole: () => showSpan(wholeSpan()) };
}
