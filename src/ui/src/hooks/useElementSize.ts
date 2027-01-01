import { useLayoutEffect, useState, type RefObject } from 'react';
import { observeSize } from './observeSize';

type Size = { width: number; height: number };

/** The content box, as a ResizeObserver reports it. */
function contentSize(el: HTMLElement): Size {
  const style = getComputedStyle(el);
  const px = (value: string) => Number.parseFloat(value) || 0;
  const rect = el.getBoundingClientRect();
  return {
    width: Math.max(
      0,
      rect.width -
        px(style.paddingLeft) -
        px(style.paddingRight) -
        px(style.borderLeftWidth) -
        px(style.borderRightWidth),
    ),
    height: Math.max(
      0,
      rect.height -
        px(style.paddingTop) -
        px(style.paddingBottom) -
        px(style.borderTopWidth) -
        px(style.borderBottomWidth),
    ),
  };
}

/** The size of the content box. Measured before the first paint, so nothing is drawn at size zero. */
export function useElementSize(ref: RefObject<HTMLElement | null>): Size {
  const [size, setSize] = useState<Size>({ width: 0, height: 0 });
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const update = ({ width, height }: Size) =>
      setSize((old) => (old.width === width && old.height === height ? old : { width, height }));
    update(contentSize(el));
    return observeSize([el], ([entry]) => {
      if (entry) update(entry.contentRect);
    });
  }, [ref]);
  return size;
}
