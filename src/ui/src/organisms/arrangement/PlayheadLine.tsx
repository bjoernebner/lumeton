import { useLayoutEffect, useRef, type RefObject } from 'react';
import { SCROLLBAR_W } from '../../lib/rowGeometry';
import { Playhead } from './Playhead';

/**
 * A line over the time strip and the lanes, down to the end of the ghost lane. It follows the scroll by
 * transform and outside of React, so a scroll renders nothing.
 */
export function PlayheadLine({
  scrollRef,
  width,
  beatPx,
}: {
  scrollRef: RefObject<HTMLDivElement | null>;
  width: number;
  beatPx: number;
}) {
  const clipRef = useRef<HTMLDivElement>(null);
  const shiftRef = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const el = scrollRef.current;
    const clip = clipRef.current;
    const shift = shiftRef.current;
    const lastLane = el?.querySelector('.arrangement-ghost-lane');
    if (!el || !clip?.parentElement || !shift || !lastLane) return;
    const view = clip.parentElement;
    const follow = () => {
      shift.style.transform = `translateX(${-el.scrollLeft}px)`;
      const below = view.getBoundingClientRect().bottom - lastLane.getBoundingClientRect().bottom;
      clip.style.bottom = `max(${SCROLLBAR_W}px, ${below}px)`;
    };
    // The height also changes without a scroll.
    const observer = new ResizeObserver(follow);
    observer.observe(el);
    if (lastLane.previousElementSibling) observer.observe(lastLane.previousElementSibling);
    el.addEventListener('scroll', follow, { passive: true });
    return () => {
      observer.disconnect();
      el.removeEventListener('scroll', follow);
    };
  }, [scrollRef]);
  return (
    <div ref={clipRef} className="arrangement-playhead-clip" style={{ width }}>
      <div ref={shiftRef} className="arrangement-playhead-shift">
        <Playhead beatPx={beatPx} />
      </div>
    </div>
  );
}
