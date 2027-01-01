import { clamp } from '../../lib/clamp';
import { onPixel } from '../../lib/onPixel';

export function placeOnPixel(element: HTMLElement, left: number, top: number) {
  element.style.transform = `translate(${onPixel(left)}px, ${onPixel(top)}px)`;
}

/**
 * Keeps a word of length `size` inside the view. It leaves the view together with its `anchor`, so words do
 * not pile up at the edge.
 */
export function startInView(start: number, size: number, anchor: number, view: number): number {
  return clamp(start, Math.min(0, anchor), Math.max(view, anchor) - size);
}
