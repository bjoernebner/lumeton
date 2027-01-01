import {
  useRef,
  useState,
  type CSSProperties,
  type PointerEvent as ReactPointerEvent,
} from 'react';
import { clamp, clamp01 } from '../lib/clamp';
import { cx } from '../lib/cx';
import { whenPointerIsLetGo } from '../lib/heldFlash';
import { Tooltip } from './Tooltip';

/** With Shift the value moves this much slower than the pointer. */
const FINE_FACTOR = 10;

interface Press {
  readonly pointerId: number;
  /** The way of the cap in pixels. */
  readonly travel: number;
  /** Where the cap stands at a value. */
  readonly capAt: (value: number) => DOMRect;
  readonly letGo: () => void;
  originX: number;
  start: number;
  fine: boolean;
  value: number;
}

/**
 * A slider that only has a value while it is held. The value jumps to the press and follows the pointer;
 * letting go empties the track. `value` is what the track shows, null for an empty one, and `readout` stands
 * at the cap while it is held.
 */
export function HoldSlider({
  value,
  max,
  readout,
  ariaLabel,
  onHold,
  onLetGo,
}: {
  value: number | null;
  /** From 0, in whole steps. */
  max: number;
  readout: string | null;
  ariaLabel: string;
  /** Returns false when the value may not be held, which ends the press. */
  onHold: (value: number) => boolean;
  /** Also when the pointer is lost or the window loses the focus. */
  onLetGo: () => void;
}) {
  const press = useRef<Press | null>(null);
  const [cap, setCap] = useState<DOMRect | null>(null);

  const hold = (current: Press, next: number) => {
    current.value = next;
    if (onHold(next)) setCap(current.capAt(next));
    else current.letGo();
  };

  const onPointerDown = (e: ReactPointerEvent<HTMLDivElement>) => {
    if (e.button !== 0) return;
    e.preventDefault();
    e.stopPropagation();
    const track = e.currentTarget;
    const { left, top, width, height } = track.getBoundingClientRect();
    const capWidth =
      Number.parseFloat(getComputedStyle(track).getPropertyValue('--percent-thumb-w')) || 0;
    const travel = Math.max(1, width - capWidth);
    const start = Math.round(clamp01((e.clientX - left - capWidth / 2) / travel) * max);
    const listening = new AbortController();
    const current: Press = {
      pointerId: e.pointerId,
      travel,
      capAt: (at) => new DOMRect(left + (at / max) * travel, top, capWidth, height),
      letGo: () => {
        listening.abort();
        if (press.current !== current) return;
        press.current = null;
        setCap(null);
        onLetGo();
      },
      originX: e.clientX,
      start,
      fine: e.shiftKey,
      value: start,
    };
    press.current = current;
    whenPointerIsLetGo(track, e.pointerId, current.letGo);
    window.addEventListener('blur', current.letGo, { signal: listening.signal });
    hold(current, start);
  };

  const onPointerMove = (e: ReactPointerEvent<HTMLDivElement>) => {
    const current = press.current;
    if (!current || current.pointerId !== e.pointerId) return;
    // Shift may change during a drag, which then goes on from the current value.
    if (e.shiftKey !== current.fine) {
      current.fine = e.shiftKey;
      current.start = current.value;
      current.originX = e.clientX;
    }
    const moved = ((e.clientX - current.originX) / current.travel) * max;
    const next = clamp(
      Math.round(current.start + moved / (current.fine ? FINE_FACTOR : 1)),
      0,
      max,
    );
    if (next !== current.value) hold(current, next);
  };

  return (
    <div
      className={cx('percent-slider', cap && 'is-held')}
      aria-label={ariaLabel}
      style={{ ['--percent-t' as string]: String((value ?? 0) / max) } as CSSProperties}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
    >
      {value === null ? null : (
        <>
          <div className="percent-slider-fill" aria-hidden />
          <div className="percent-slider-thumb" aria-hidden />
        </>
      )}
      {cap && readout !== null ? <Tooltip anchor={cap} text={readout} /> : null}
    </div>
  );
}
