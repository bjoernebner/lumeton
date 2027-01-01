import { useLayoutEffect, useRef } from 'react';
import { useWheelSteps } from '../hooks/useWheelSteps';
import { cx } from '../lib/cx';
import { lastWindowStart } from '../lib/movingWindow';

/**
 * A scrollbar that moves in whole places, for the pad rows and the tracks of Perform. It scrolls an empty
 * strip as long as all places, so the browser draws a normal scrollbar.
 */
export function PagingScrollbar({
  orientation,
  start,
  size,
  count,
  placePx,
  ariaLabel,
  onMove,
}: {
  /** `upright` for rows, `across` for tracks. */
  orientation: 'upright' | 'across';
  /** The first visible place. */
  start: number;
  /** Visible places. */
  size: number;
  count: number;
  placePx: number;
  ariaLabel: string;
  onMove: (start: number) => void;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const across = orientation === 'across';
  const lastStart = lastWindowStart(size, count);
  useWheelSteps(ref, { start, lastStart, setStart: onMove });

  // Follows a window that was moved elsewhere. During a drag the offset already rounds to `start`, so the bar
  // is left alone.
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el || placePx <= 0) return;
    const offset = across ? el.scrollLeft : el.scrollTop;
    if (Math.round(offset / placePx) === start) return;
    if (across) el.scrollLeft = start * placePx;
    else el.scrollTop = start * placePx;
  }, [across, start, placePx]);

  const length = size * placePx;
  return (
    <div
      ref={ref}
      className={cx('paging-scrollbar', `is-${orientation}`)}
      style={across ? { width: length } : { height: length }}
      aria-label={ariaLabel}
      onScroll={(e) => {
        const offset = across ? e.currentTarget.scrollLeft : e.currentTarget.scrollTop;
        const next = Math.min(lastStart, Math.max(0, Math.round(offset / placePx)));
        if (next !== start) onMove(next);
      }}
    >
      <div className="paging-scrollbar-places">
        {Array.from({ length: count }, (_, place) => (
          <span
            key={place}
            className="paging-scrollbar-place"
            style={across ? { width: placePx } : { height: placePx }}
          />
        ))}
      </div>
    </div>
  );
}
