import { useRef, type CSSProperties, type PointerEvent as ReactPointerEvent } from 'react';
import { clamp } from '../lib/clamp';

/** A press this close to an end of the thumb grabs that end. */
const THUMB_END_PX = 6;
/** `--ui-scrollbar` in the CSS. */
const BAR_H = 12;
/** Dragging the middle down by this much halves the visible beats, dragging it up doubles them. */
const ZOOM_DOUBLING_PX = 60;

/**
 * A scrollbar that also zooms. Drag the middle of the thumb sideways to scroll, up or down to zoom around the
 * grabbed beat; drag an end to zoom with the other end fixed; double-click to show everything
 * (`onShowWhole`). All values are in beats.
 */
export function ZoomScrollbar({
  width,
  firstBeat,
  shownBeats,
  length,
  style,
  onScrollTo,
  onShow,
  onShowWhole,
}: {
  width: number;
  firstBeat: number;
  shownBeats: number;
  length: number;
  style?: CSSProperties;
  onScrollTo: (firstBeat: number) => void;
  /** At the zoom limit the end named by `keep` stays. */
  onShow: (first: number, last: number, keep?: 'first' | 'last') => void;
  onShowWhole: () => void;
}) {
  const pxPerBeat = width / Math.max(1e-6, length);
  const thumbLeft = firstBeat * pxPerBeat;
  const thumbWidth = Math.max(2 * THUMB_END_PX, Math.min(width, shownBeats * pxPerBeat));
  // As they were at the press, so the fixed end stays exactly there and the scale does not change during a
  // zoom.
  const drag = useRef<{
    x: number;
    y: number;
    /** The beat under the pointer, which stays there while the middle zooms. */
    anchor: number;
    part: 'start' | 'end' | 'middle';
    first: number;
    last: number;
    pxPerBeat: number;
  } | null>(null);
  const onPointerDown = (e: ReactPointerEvent<HTMLDivElement>) => {
    if (e.button !== 0) return;
    e.stopPropagation();
    const into = e.clientX - e.currentTarget.getBoundingClientRect().left;
    const part =
      into <= THUMB_END_PX ? 'start' : into >= thumbWidth - THUMB_END_PX ? 'end' : 'middle';
    drag.current = {
      x: e.clientX,
      y: e.clientY,
      anchor: (thumbLeft + into) / pxPerBeat,
      part,
      first: firstBeat,
      last: firstBeat + shownBeats,
      pxPerBeat,
    };
    e.currentTarget.setPointerCapture(e.pointerId);
  };
  const onPointerMove = (e: ReactPointerEvent<HTMLDivElement>) => {
    const held = drag.current;
    if (!held) return;
    const beats = (e.clientX - held.x) / held.pxPerBeat;
    if (held.part === 'middle') {
      const span = held.last - held.first;
      const shown = clamp(span / 2 ** ((e.clientY - held.y) / ZOOM_DOUBLING_PX), 1e-3, length);
      if (shown === span) {
        onScrollTo(clamp(held.first + beats, 0, length - span));
        return;
      }
      const share = (held.anchor - held.first) / span;
      const first = clamp(held.anchor + beats - share * shown, 0, length - shown);
      onShow(first, first + shown);
    } else if (held.part === 'start') {
      onShow(clamp(held.first + beats, 0, held.last - 1e-3), held.last, 'last');
    } else {
      onShow(held.first, clamp(held.last + beats, held.first + 1e-3, length));
    }
  };
  return (
    <div className="zoom-scrollbar" style={{ ...style, width, height: BAR_H }}>
      <div
        className="zoom-scrollbar-thumb"
        style={{ left: thumbLeft, width: thumbWidth }}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={() => {
          drag.current = null;
        }}
        onPointerCancel={() => {
          drag.current = null;
        }}
        onDoubleClick={onShowWhole}
      >
        <span className="zoom-scrollbar-end is-start" />
        <span className="zoom-scrollbar-end is-end" />
      </div>
    </div>
  );
}
