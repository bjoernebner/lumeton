import {
  useRef,
  useState,
  type CSSProperties,
  type PointerEvent as ReactPointerEvent,
} from 'react';
import { clamp01 } from '../lib/clamp';
import { cx } from '../lib/cx';
import { useKeyGesture } from '../hooks/useKeyGesture';

/**
 * The slider for shares from 0 to 1. A press never moves the value; the cap moves by the drag, so nothing
 * jumps. `locked` means the value follows a curve. `centered` fills from the middle, `upright` stands on end
 * with 0 at the bottom.
 */
export function PercentSlider({
  value,
  onChange,
  onChangeEnd,
  onReset,
  locked = false,
  ariaLabel = 'Value',
  fill,
  track,
  centered = false,
  upright = false,
}: {
  value: number;
  onChange?: (v: number) => void;
  /** Pointer up, or a key was released. */
  onChangeEnd?: () => void;
  /** A double-click resets the value. */
  onReset?: () => void;
  locked?: boolean;
  ariaLabel?: string;
  /** A CSS color. */
  fill?: string;
  /** A CSS background that replaces the fill, e.g. all hues. */
  track?: string;
  centered?: boolean;
  upright?: boolean;
}) {
  // Follows the pointer during a drag, without waiting for the engine.
  const [dragValue, setDragValue] = useState<number | null>(null);
  // Read once per gesture, so a move reads no layout.
  const travelRef = useRef<{
    origin: number;
    thumbSize: number;
    travel: number;
    startAlong: number;
    startValue: number;
  } | null>(null);
  const v = clamp01(dragValue ?? value);
  const pct = Math.round(v * 100);

  const valueAt = (e: { clientX: number; clientY: number }) => {
    const m = travelRef.current;
    if (!m) return v;
    const along = upright ? m.origin - e.clientY : e.clientX - m.origin;
    return clamp01(m.startValue + (along - m.startAlong) / m.travel);
  };

  const drag = (e: { clientX: number; clientY: number }) => {
    const next = valueAt(e);
    setDragValue(next);
    onChange?.(next);
  };

  const onPointerDown = (e: ReactPointerEvent<HTMLDivElement>) => {
    if (locked) return;
    e.preventDefault();
    e.stopPropagation();
    const el = e.currentTarget;
    const rect = el.getBoundingClientRect();
    const thumbSize =
      Number.parseFloat(getComputedStyle(el).getPropertyValue('--percent-thumb-w')) || 0;
    const length = upright ? rect.height : rect.width;
    if (length <= 0) return;
    // The same span as in the CSS: the thumb moves over (length - thumb size).
    const origin = upright ? rect.bottom : rect.left;
    travelRef.current = {
      origin,
      thumbSize,
      travel: Math.max(1, length - thumbSize),
      startAlong: upright ? origin - e.clientY : e.clientX - origin,
      startValue: v,
    };
    el.setPointerCapture(e.pointerId);
    setDragValue(v);
  };

  const onPointerMove = (e: ReactPointerEvent<HTMLDivElement>) => {
    if (locked || !e.currentTarget.hasPointerCapture(e.pointerId)) return;
    drag(e);
  };

  const keyGesture = useKeyGesture(onChangeEnd);

  const endPointer = (e: ReactPointerEvent<HTMLDivElement>) => {
    if (!e.currentTarget.hasPointerCapture(e.pointerId)) return;
    e.currentTarget.releasePointerCapture(e.pointerId);
    const final = valueAt(e);
    if (final !== v) onChange?.(final);
    travelRef.current = null;
    setDragValue(null);
    onChangeEnd?.();
  };

  const style = {
    ['--percent-t' as string]: String(v),
    ...(track ? { ['--percent-track' as string]: track } : {}),
    ...(fill ? { ['--percent-fill' as string]: fill } : {}),
  } as CSSProperties;

  return (
    <div
      role="slider"
      tabIndex={locked ? -1 : 0}
      aria-label={ariaLabel}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={pct}
      aria-orientation={upright ? 'vertical' : 'horizontal'}
      aria-readonly={locked || undefined}
      className={cx(
        'percent-slider',
        track && 'has-track',
        centered && 'is-centered',
        upright && 'is-upright',
        locked && 'is-locked',
        dragValue !== null && 'is-held',
      )}
      style={style}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={endPointer}
      onPointerCancel={endPointer}
      onDoubleClick={(e) => {
        if (locked || !onReset) return;
        e.stopPropagation();
        onReset();
      }}
      onKeyDown={(e) => {
        if (locked) return;
        const next = keyValue(e.key, v, e.shiftKey ? 0.1 : 0.01);
        if (next === null) return;
        e.preventDefault();
        onChange?.(next);
        keyGesture.moved();
      }}
      onKeyUp={keyGesture.onKeyUp}
      onBlur={keyGesture.onBlur}
    >
      <div className="percent-slider-fill" aria-hidden />
      {locked && track ? <div className="percent-slider-mark" aria-hidden /> : null}
      <div className="percent-slider-thumb" aria-hidden />
    </div>
  );
}

function keyValue(key: string, value: number, step: number): number | null {
  if (key === 'ArrowLeft' || key === 'ArrowDown') return clamp01(value - step);
  if (key === 'ArrowRight' || key === 'ArrowUp') return clamp01(value + step);
  if (key === 'Home') return 0;
  if (key === 'End') return 1;
  return null;
}
