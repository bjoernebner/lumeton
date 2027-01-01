/** A window of `size` places out of `count` that moves one place at a time. */

/** The last start at which the window is full. */
export function lastWindowStart(size: number, count: number): number {
  return Math.max(0, count - size);
}

export function clampWindowStart(start: number, size: number, count: number): number {
  return Math.max(0, Math.min(start, lastWindowStart(size, count)));
}

/** Moves the window as little as possible to show place `index`. */
export function windowStartShowing(start: number, size: number, index: number): number {
  if (index < start) return index;
  if (index >= start + size) return index - size + 1;
  return start;
}

/**
 * Moves the window as little as possible to show `count` places from `first`. A span wider than the window
 * shows its start.
 */
export function windowStartShowingSpan(
  start: number,
  size: number,
  first: number,
  count: number,
): number {
  if (count >= size || first < start) return first;
  if (first + count > start + size) return first + count - size;
  return start;
}
