import { useEffect, useEffectEvent } from 'react';

export interface TourPlace {
  readonly selector: string;
  /** For a thing that fills its bar or strip to the edge. */
  readonly inset?: { readonly x: number; readonly y: number };
}

export const tourPlaces = {
  libraryEntry: (id: string): TourPlace => ({ selector: `[data-tour="entry/${id}"]` }),
  /** Without a free pad the row where a new one starts. */
  freePad: (trackId: string): TourPlace => ({
    selector: `[data-tour="pads/${trackId}"] [data-tour="empty"]`,
  }),
  startCell: (trackId: string): TourPlace => ({
    selector: `[data-tour="pads/${trackId}"] [data-tour="start"]`,
  }),
  preview: { selector: '[data-tour="preview"] > :last-child' },
  speed: (groupId: string): TourPlace => ({
    selector: `[data-tour="speed/${groupId}"] > *`,
    inset: { x: 3, y: 3 },
  }),
  tab: (workspace: 'arrange' | 'patch'): TourPlace => ({
    selector: `[data-tour="tab/${workspace}"]`,
    inset: { x: 1, y: 6 },
  }),
};

/** Null while the place is missing or scrolled out of view. */
export function shownBox({ selector, inset = { x: 0, y: 0 } }: TourPlace): DOMRect | null {
  const element = document.querySelector(selector);
  if (!element) return null;
  const box = element.getBoundingClientRect();
  if (box.width === 0) return null;
  const x = box.left + box.width / 2;
  const y = box.top + box.height / 2;
  for (let view = element.parentElement; view; view = view.parentElement) {
    if (getComputedStyle(view).overflowY === 'visible') continue;
    const { left, right, top, bottom } = view.getBoundingClientRect();
    if (x < left || x > right || y < top || y > bottom) return null;
  }
  return new DOMRect(
    box.left + inset.x,
    box.top + inset.y,
    box.width - 2 * inset.x,
    box.height - 2 * inset.y,
  );
}

/** No event tells when a row or a pad moves on the screen, so the tour looks on every frame. */
export function useEachFrame(draw: () => void) {
  const onFrame = useEffectEvent(draw);
  useEffect(() => {
    let request = 0;
    const next = () => {
      onFrame();
      request = requestAnimationFrame(next);
    };
    next();
    return () => cancelAnimationFrame(request);
  }, []);
}
