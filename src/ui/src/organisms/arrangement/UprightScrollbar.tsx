import { useLayoutEffect, useRef, type PointerEvent, type RefObject } from 'react';
import { isZoomWheel } from '../../lib/commandKey';

const THUMB_MIN_PX = 24;

/**
 * The vertical scrollbar of the lanes. It follows the scroll outside of React, so a scroll renders nothing.
 */
export function UprightScrollbar({ scrollRef }: { scrollRef: RefObject<HTMLDivElement | null> }) {
  const barRef = useRef<HTMLDivElement>(null);
  const thumbRef = useRef<HTMLDivElement>(null);
  /** Where the thumb was grabbed. */
  const held = useRef<{ y: number; scrollTop: number } | null>(null);

  useLayoutEffect(() => {
    const el = scrollRef.current;
    const bar = barRef.current;
    const thumb = thumbRef.current;
    if (!el || !bar || !thumb) return;
    const fit = () => {
      const travel = el.scrollHeight - el.clientHeight;
      bar.classList.toggle('is-needed', travel > 0);
      if (travel <= 0) return;
      const room = bar.clientHeight;
      const length = Math.max(THUMB_MIN_PX, (room * el.clientHeight) / el.scrollHeight);
      thumb.style.height = `${length}px`;
      thumb.style.transform = `translateY(${(el.scrollTop / travel) * (room - length)}px)`;
    };
    // The size also changes without a scroll.
    const observer = new ResizeObserver(fit);
    observer.observe(el);
    if (el.firstElementChild) observer.observe(el.firstElementChild);
    el.addEventListener('scroll', fit, { passive: true });
    return () => {
      observer.disconnect();
      el.removeEventListener('scroll', fit);
    };
  }, [scrollRef]);

  const letGo = () => {
    held.current = null;
  };
  return (
    <div className="arrangement-upright-column">
      <div ref={barRef} className="arrangement-upright-bar" style={{ bottom: 0 }}>
        <div
          ref={thumbRef}
          className="arrangement-upright-thumb"
          aria-hidden
          onPointerDown={(e) => {
            const el = scrollRef.current;
            if (e.button !== 0 || !el) return;
            e.preventDefault();
            e.stopPropagation();
            e.currentTarget.setPointerCapture(e.pointerId);
            held.current = { y: e.clientY, scrollTop: el.scrollTop };
          }}
          onPointerMove={(e: PointerEvent<HTMLElement>) => {
            const el = scrollRef.current;
            const bar = barRef.current;
            if (!held.current || !el || !bar) return;
            const room = bar.clientHeight - e.currentTarget.offsetHeight;
            const travel = el.scrollHeight - el.clientHeight;
            if (room <= 0) return;
            el.scrollTop = held.current.scrollTop + ((e.clientY - held.current.y) / room) * travel;
          }}
          onPointerUp={letGo}
          onPointerCancel={letGo}
          // The wheel over the thumb scrolls too; Ctrl+wheel zooms the timeline.
          onWheel={(e) => {
            const el = scrollRef.current;
            if (el && !isZoomWheel(e)) el.scrollTop += e.deltaY;
          }}
        />
      </div>
    </div>
  );
}
