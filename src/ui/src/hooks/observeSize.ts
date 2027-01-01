import { flushSync } from 'react-dom';

/**
 * Calls `measure` when one of the elements changes its size, and returns the function that ends it. The
 * observer runs after the layout and before the paint, so the state that `measure` sets has to render
 * synchronously. Otherwise one frame shows the new layout with the old sizes, which flickers when a dock folds.
 */
export function observeSize(
  elements: Iterable<Element>,
  measure: (entries: readonly ResizeObserverEntry[]) => void,
): () => void {
  const observer = new ResizeObserver((entries) => flushSync(() => measure(entries)));
  for (const element of elements) observer.observe(element);
  return () => observer.disconnect();
}
