import { useRef, useState, type KeyboardEvent, type PointerEvent } from 'react';
import { cx } from '../lib/cx';
import { KnobFace } from '../atoms/KnobFace';
import { useKeyGesture } from '../hooks/useKeyGesture';
import { passedDragThreshold } from '../lib/dragThreshold';

/** Pointer travel for the whole range. */
const DRAG_RANGE_PX = 160;
const FINE_DRAG_RANGE_PX = 600;

/**
 * A knob for a value from 0 to 1. Drag up or right to turn it up, with Shift for fine steps; the arrow keys
 * work too. The band fills from `defaultValue` at the top, or from the start with `level`. A double-click,
 * Delete or Backspace resets it.
 */
export function Knob({
  value,
  defaultValue,
  step,
  onChange,
  onChangeEnd,
  onReset,
  valueText,
  accent,
  level = false,
  small = false,
  ariaLabel,
}: {
  value: number;
  /** The neutral value. Without it the knob cannot be reset. */
  defaultValue?: number;
  /** Values land on whole steps. */
  step: number;
  onChange: (v: number) => void;
  /** After a drag, a key step or a reset. */
  onChangeEnd?: () => void;
  /** Replaces the reset to `defaultValue`. */
  onReset?: () => void;
  /** For screen readers. */
  valueText: string;
  /** Ink when omitted. */
  accent?: string;
  /** The band fills from its start instead of from the middle. */
  level?: boolean;
  /** For the compact mixer. */
  small?: boolean;
  ariaLabel: string;
}) {
  const drag = useRef<{
    y: number;
    x: number;
    v: number;
    moved: boolean;
    pointerId: number;
  } | null>(null);
  // Follows the pointer until the value comes back.
  const [draft, setDraft] = useState<number | null>(null);
  const [held, setHeld] = useState(false);
  const shown = Math.min(1, Math.max(0, draft ?? value));

  const snap = (v: number) => {
    return Math.min(1, Math.max(0, Number((Math.round(v / step) * step).toFixed(6))));
  };

  const commit = (v: number) => {
    const snapped = snap(v);
    if (drag.current) setDraft(snapped);
    if (snapped !== shown) onChange(snapped);
  };
  const reset = () => {
    if (onReset) {
      onReset();
      return;
    }
    if (defaultValue === undefined) return;
    if (defaultValue !== value) onChange(defaultValue);
    onChangeEnd?.();
  };

  const onPointerDown = (e: PointerEvent<HTMLDivElement>) => {
    if (e.button !== 0) return;
    e.preventDefault();
    e.stopPropagation();
    e.currentTarget.setPointerCapture(e.pointerId);
    // The keys work after a click, but the focus ring is only for keyboard focus.
    e.currentTarget.focus({ focusVisible: false });
    drag.current = { y: e.clientY, x: e.clientX, v: value, moved: false, pointerId: e.pointerId };
    setHeld(true);
  };
  const onPointerMove = (e: PointerEvent<HTMLDivElement>) => {
    const d = drag.current;
    if (!d || d.pointerId !== e.pointerId) return;
    const dy = d.y - e.clientY;
    const dx = e.clientX - d.x;
    if (!d.moved && !passedDragThreshold(dx, dy)) return;
    d.moved = true;
    commit(d.v + (dy + dx) / (e.shiftKey ? FINE_DRAG_RANGE_PX : DRAG_RANGE_PX));
  };
  const keyGesture = useKeyGesture(onChangeEnd);
  const end = () => {
    if (drag.current?.moved) onChangeEnd?.();
    drag.current = null;
    setDraft(null);
    setHeld(false);
  };
  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.key === 'Delete' || e.key === 'Backspace') {
      e.preventDefault();
      e.stopPropagation();
      reset();
      return;
    }
    const map: Record<string, number | undefined> = {
      ArrowUp: value + step,
      ArrowRight: value + step,
      ArrowDown: value - step,
      ArrowLeft: value - step,
      PageUp: value + 10 * step,
      PageDown: value - 10 * step,
      Home: 0,
      End: 1,
    };
    const next = map[e.key];
    if (next === undefined) return;
    e.preventDefault();
    e.stopPropagation();
    commit(next);
    keyGesture.moved();
  };

  return (
    <div
      className={cx('knob', held && 'is-held')}
      style={accent ? { ['--knob-accent' as string]: accent } : undefined}
    >
      <div
        className={cx('knob-dial', small && 'is-small')}
        role="slider"
        tabIndex={0}
        aria-label={ariaLabel}
        aria-valuemin={0}
        aria-valuemax={1}
        aria-valuenow={shown}
        aria-valuetext={valueText}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={end}
        onPointerCancel={end}
        onKeyDown={onKeyDown}
        onKeyUp={keyGesture.onKeyUp}
        onBlur={keyGesture.onBlur}
        onDoubleClick={(e) => {
          e.stopPropagation();
          e.preventDefault();
          drag.current = null;
          setDraft(null);
          reset();
        }}
      >
        <KnobFace face={{ kind: level ? 'level' : 'center', share: shown }} small={small} />
      </div>
    </div>
  );
}
