import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react';
import { flushSync } from 'react-dom';
import { observeSize } from './observeSize';

/** Extra rows above and below the visible ones, so scrolling shows no gap. */
const SPARE_ROWS = 12;
/** The window moves in steps of this many rows, so most scroll events render nothing. */
const WINDOW_STEP = 6;

function scrollerOf(list: HTMLElement): HTMLElement | null {
  for (let el = list.parentElement; el; el = el.parentElement) {
    if (/auto|scroll/.test(getComputedStyle(el).overflowY)) return el;
  }
  return null;
}

/**
 * Renders only the visible rows of a long list with a fixed row height. Put `listRef` on the element that
 * holds only the rows, render those from `first` to before `end`, and use `room` as its style to keep the
 * space of the others.
 */
export function useRowWindow<List extends HTMLElement>(rowCount: number, rowHeight: number) {
  const listRef = useRef<List>(null);
  const [view, setView] = useState({ first: 0, end: 0 });

  const measure = useCallback(() => {
    const list = listRef.current;
    const scroller = list && scrollerOf(list);
    if (!scroller) return;
    const above = scroller.getBoundingClientRect().top - list.getBoundingClientRect().top;
    const top = above / rowHeight - SPARE_ROWS;
    const bottom = (above + scroller.clientHeight) / rowHeight + SPARE_ROWS;
    const first = Math.max(0, Math.floor(top / WINDOW_STEP) * WINDOW_STEP);
    const end = Math.max(first, Math.ceil(bottom / WINDOW_STEP) * WINDOW_STEP);
    setView((old) => (old.first === first && old.end === end ? old : { first, end }));
  }, [rowHeight]);

  // Something above the list may have changed its size.
  useLayoutEffect(measure);
  useEffect(() => {
    const scroller = listRef.current && scrollerOf(listRef.current);
    if (!scroller) return;
    // Synchronously, or the new part of the list would be empty for a moment.
    const onScroll = () => flushSync(measure);
    scroller.addEventListener('scroll', onScroll, { passive: true });
    const endObserving = observeSize([scroller, ...scroller.children], measure);
    return () => {
      scroller.removeEventListener('scroll', onScroll);
      endObserving();
    };
  }, [measure]);

  /** Scrolls as little as possible, also to a row that is not rendered. */
  const scrollToRow = useCallback(
    (row: number) => {
      const list = listRef.current;
      const scroller = list && scrollerOf(list);
      if (!scroller) return;
      const listTop = list.getBoundingClientRect().top - scroller.getBoundingClientRect().top;
      const above = listTop + row * rowHeight;
      const below = above + rowHeight - scroller.clientHeight;
      if (above < 0) scroller.scrollBy(0, above);
      else if (below > 0) scroller.scrollBy(0, below);
    },
    [rowHeight],
  );

  const scrollToTop = useCallback(() => {
    if (listRef.current) scrollerOf(listRef.current)?.scrollTo(0, 0);
  }, []);

  const first = Math.min(view.first, rowCount);
  const end = Math.min(view.end, rowCount);
  const room = { paddingTop: first * rowHeight, paddingBottom: (rowCount - end) * rowHeight };
  return { listRef, first, end, room, scrollToRow, scrollToTop };
}
