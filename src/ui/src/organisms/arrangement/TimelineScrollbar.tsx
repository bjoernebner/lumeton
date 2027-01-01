import { useEffect, useState, type RefObject } from 'react';
import { ZoomScrollbar } from '../../molecules/ZoomScrollbar';

/** The `ZoomScrollbar` of the lanes. It follows the scroll itself, so a scroll renders only this bar. */
export function TimelineScrollbar({
  scrollRef,
  width,
  beatPx,
  length,
  onShow,
  onShowWhole,
}: {
  scrollRef: RefObject<HTMLDivElement | null>;
  width: number;
  beatPx: number;
  /** In beats. */
  length: number;
  onShow: (first: number, last: number, keep?: 'first' | 'last') => void;
  onShowWhole: () => void;
}) {
  const [scrollLeft, setScrollLeft] = useState(0);
  useEffect(() => {
    const el = scrollRef.current;
    if (!el) return;
    const read = () => setScrollLeft(el.scrollLeft);
    read();
    el.addEventListener('scroll', read, { passive: true });
    return () => el.removeEventListener('scroll', read);
  }, [scrollRef]);
  return (
    <ZoomScrollbar
      width={width}
      firstBeat={scrollLeft / beatPx}
      shownBeats={width / beatPx}
      length={length}
      onScrollTo={(first) => {
        const el = scrollRef.current;
        if (el) el.scrollLeft = first * beatPx;
      }}
      onShow={onShow}
      onShowWhole={onShowWhole}
    />
  );
}
