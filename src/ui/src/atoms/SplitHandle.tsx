import type { KeyboardEvent as ReactKeyboardEvent, PointerEvent as ReactPointerEvent } from 'react';
import { cx } from '../lib/cx';

/**
 * A divider between two panes. It moves by dragging or with the arrow keys, Home and End jump to the limits,
 * and a double-click resets it. With `across` the `value` is the height of the pane below, with `upright` the
 * width of the pane on the left.
 */
export function SplitHandle({
  orientation = 'across',
  value,
  min,
  max,
  step,
  ariaLabel,
  onResize,
  onDragStart,
  onDrag,
  onReset,
}: {
  orientation?: 'across' | 'upright';
  value: number;
  min: number;
  max: number;
  step: number;
  /** For screen readers, e.g. "Height of the pads". */
  ariaLabel: string;
  /** By keyboard, limited to the range. */
  onResize: (value: number) => void;
  onDragStart?: (e: ReactPointerEvent<HTMLDivElement>) => void;
  onDrag: (e: ReactPointerEvent<HTMLDivElement>) => void;
  /** On a double-click. */
  onReset: () => void;
}) {
  const upright = orientation === 'upright';
  const onPointerDown = (e: ReactPointerEvent<HTMLDivElement>) => {
    e.preventDefault();
    e.currentTarget.setPointerCapture(e.pointerId);
    onDragStart?.(e);
  };

  const onPointerMove = (e: ReactPointerEvent<HTMLDivElement>) => {
    if (e.currentTarget.hasPointerCapture(e.pointerId)) onDrag(e);
  };

  const onKeyDown = (e: ReactKeyboardEvent<HTMLDivElement>) => {
    const keys: Record<string, number | undefined> = upright
      ? { ArrowRight: value + step, ArrowLeft: value - step, Home: min, End: max }
      : { ArrowUp: value + step, ArrowDown: value - step, Home: min, End: max };
    const next = keys[e.key];
    if (next === undefined) return;
    e.preventDefault();
    e.stopPropagation();
    onResize(Math.min(max, Math.max(min, next)));
  };

  return (
    <div
      className={cx('split-handle', upright && 'is-upright')}
      role="separator"
      tabIndex={0}
      aria-orientation={upright ? 'vertical' : 'horizontal'}
      aria-label={ariaLabel}
      aria-valuenow={Math.round(value)}
      aria-valuemin={Math.round(min)}
      aria-valuemax={Math.round(max)}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onKeyDown={onKeyDown}
      onDoubleClick={onReset}
    />
  );
}
