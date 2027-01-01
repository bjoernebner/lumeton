import {
  useEffect,
  useEffectEvent,
  useRef,
  useState,
  type KeyboardEvent as ReactKeyboardEvent,
  type PointerEvent as ReactPointerEvent,
} from 'react';
import { ColorSwatch } from '../atoms/ColorSwatch';
import { useBlurOnPressOutside } from '../hooks/useBlurOnPressOutside';
import { useKeyGesture } from '../hooks/useKeyGesture';
import { cx } from '../lib/cx';
import { passedDragThreshold } from '../lib/dragThreshold';
import { unitDecimals } from '../lib/unitDecimals';

/** Pointer travel per step. */
const STEP_PX = 4;
/**
 * Wheel travel per step: a mouse wheel sends at least this much per notch, a touchpad many small events that
 * add up.
 */
const WHEEL_STEP_PX = 50;
/** After this pause the wheel gesture ends and becomes one undo step. */
const WHEEL_IDLE_MS = 400;

/**
 * `well` for Inspector and Settings, `small` for graph cards and the rail, `part` inside a
 * `NumberFieldGroup`.
 */
export type NumberFieldForm = 'well' | 'small' | 'part';

/** Pressing one of these on a focused field starts typing. */
const NUMBER_KEY = /^[\d.,-]$/;

/** Null when the text is no number. A comma counts as the decimal point. */
function typedNumber(text: string): number | null {
  const n = Number(text.trim().replace(',', '.'));
  return text.trim() !== '' && Number.isFinite(n) ? n : null;
}

/**
 * The number field of the app. Drag it, use the wheel or the arrow keys while it has focus, or double-click,
 * press Enter or type a digit to enter a number; Shift makes finer steps. A number outside `min` to `max`
 * goes to the nearest limit, and other text changes nothing.
 *
 * With `live` every step is sent, followed by `onChangeEnd`; without it only the last value at the end.
 * `locked` means the value follows a curve, `inactive` that it has no effect here, for the reason in `title`.
 */
export function NumberField({
  value,
  onChange,
  onChangeEnd,
  live = false,
  min,
  max,
  step = 1,
  decimals: unitlessDecimals = 0,
  unit,
  swatch,
  format,
  parse = typedNumber,
  onUnparsedText,
  turn,
  wrap = false,
  ariaLabel,
  title,
  locked = false,
  inactive = false,
  form = 'well',
  partName,
  typing: typingAtOnce = false,
  onTypingEnd,
  className,
}: {
  value: number;
  onChange: (value: number) => void;
  onChangeEnd?: () => void;
  live?: boolean;
  min?: number;
  max?: number;
  /** For a drag, a notch or an arrow key. */
  step?: number;
  /** For a number without a unit; units bring their own (`lib/unitDecimals`). */
  decimals?: number;
  /** Shown after the number (`ms`, `%`, `°`). */
  unit?: string;
  /** The color of a hue, shown as a swatch. */
  swatch?: (value: number) => string;
  /** For numbers that decimals do not express (`1/4 T`). */
  format?: (value: number) => string;
  /** Null when the text is no number. */
  parse?: (text: string) => number | null;
  /**
   * For text that `parse` rejects. The field keeps its value, but the caller may use the text, e.g. an
   * address in a universe that the stage lacks.
   */
  onUnparsedText?: (text: string) => void;
  /**
   * The value `steps` steps on from `start`, for steps of varying size (about 1 % for milliseconds). With
   * Shift the field uses `step`.
   */
  turn?: (start: number, steps: number) => number;
  /** Goes from `max` back to `min`, for a hue. */
  wrap?: boolean;
  ariaLabel: string;
  title?: string;
  locked?: boolean;
  inactive?: boolean;
  form?: NumberFieldForm;
  /** The name in a `NumberFieldGroup` (`x`, `in`, `from`). */
  partName?: string;
  /** Starts typing at once, for an editor over a knob; `onTypingEnd` closes it. */
  typing?: boolean;
  onTypingEnd?: () => void;
  className?: string;
}) {
  const [draft, setDraft] = useState<number | null>(null);
  const [typed, setTyped] = useState<string | null>(null);
  const [dragging, setDragging] = useState(false);
  const fieldRef = useRef<HTMLSpanElement>(null);
  const typedRef = useRef<HTMLInputElement>(null);
  useBlurOnPressOutside(typedRef);
  const drag = useRef<{
    pointerId: number;
    originY: number;
    start: number;
    armed: boolean;
    fine: boolean;
  } | null>(null);
  const cancelled = useRef(false);
  // After typing ended by a key, the focus returns to the field.
  const refocus = useRef(false);
  // A digit that started the typing stays; otherwise the whole number is selected.
  const begunByKey = useRef(false);
  const wheel = useRef<{ travel: number; timer: number }>({ travel: 0, timer: 0 });
  const shown = draft ?? value;
  const still = locked || inactive;
  const decimals = unitDecimals(unit, unitlessDecimals);
  const resolution = 10 ** -decimals;
  const travel = (e: { clientY: number }, from: { originY: number }) => from.originY - e.clientY;

  const fit = (n: number, wrapAround: boolean) => {
    let next = n;
    if (wrapAround && min !== undefined && max !== undefined && max > min) {
      const span = max - min;
      next = min + ((((next - min) % span) + span) % span);
    } else {
      if (min !== undefined) next = Math.max(min, next);
      if (max !== undefined) next = Math.min(max, next);
    }
    return Number(next.toFixed(decimals));
  };

  // Fine steps are a tenth as large if the field keeps that many decimals, otherwise ten times slower.
  const fineByAmount = step / 10 >= resolution - 1e-9;
  const stepped = (start: number, steps: number, fine: boolean) => {
    if (turn && !fine) return fit(turn(start, steps), false);
    return fit(start + steps * (fine && fineByAmount ? step / 10 : step), wrap);
  };

  // With all decimals, so the width does not change during a drag.
  const printed = (n: number) => (format ? format(n) : n.toFixed(decimals));

  /** Sent at once only with `live`. */
  const move = (next: number) => {
    setDraft(next);
    if (live && next !== shown) onChange(next);
  };
  /** Without `live` the last value is sent now. */
  const finish = (last: number | null) => {
    setDraft(null);
    if (last === null) return;
    if (!live && last !== value) onChange(last);
    onChangeEnd?.();
  };

  const finishWheel = useEffectEvent(() => {
    wheel.current.travel = 0;
    finish(draft);
  });
  const wheelStep = useEffectEvent((e: WheelEvent) => {
    if (still || typed !== null) return;
    e.preventDefault();
    const delta = e.deltaY;
    if (delta === 0) return;
    const state = wheel.current;
    let dir = 0;
    // Lines and pages come from a notched wheel too.
    if (e.deltaMode !== WheelEvent.DOM_DELTA_PIXEL || Math.abs(delta) >= WHEEL_STEP_PX) {
      dir = delta < 0 ? 1 : -1;
      state.travel = 0;
    } else {
      state.travel = Math.sign(state.travel) === Math.sign(delta) ? state.travel + delta : delta;
      if (Math.abs(state.travel) >= WHEEL_STEP_PX) {
        dir = state.travel < 0 ? 1 : -1;
        state.travel = 0;
      }
    }
    if (dir !== 0) move(stepped(shown, dir, e.shiftKey));
    window.clearTimeout(state.timer);
    state.timer = window.setTimeout(finishWheel, WHEEL_IDLE_MS);
  });

  // Not passive, so a focused field does not scroll its panel.
  useEffect(() => {
    const el = fieldRef.current;
    if (!el) return;
    const onWheel = (e: WheelEvent) => {
      if (document.activeElement === el) wheelStep(e);
    };
    el.addEventListener('wheel', onWheel, { passive: false });
    const state = wheel.current;
    return () => {
      el.removeEventListener('wheel', onWheel);
      window.clearTimeout(state.timer);
    };
  }, [typed]);

  const keyGesture = useKeyGesture(() => finish(draft));

  const onPointerDown = (e: ReactPointerEvent<HTMLSpanElement>) => {
    e.stopPropagation();
    if (still || e.button !== 0) return;
    // Without this a press would start the native drag of a draggable row around the field. The field then
    // has to take the focus itself.
    e.preventDefault();
    e.currentTarget.focus();
    // At the press, because the first move of a quick drag may already lie outside.
    e.currentTarget.setPointerCapture(e.pointerId);
    drag.current = {
      pointerId: e.pointerId,
      originY: e.clientY,
      start: shown,
      armed: false,
      fine: e.shiftKey,
    };
  };
  const onPointerMove = (e: ReactPointerEvent<HTMLSpanElement>) => {
    const current = drag.current;
    if (!current || current.pointerId !== e.pointerId) return;
    if (!current.armed) {
      if (!passedDragThreshold(0, current.originY - e.clientY)) return;
      current.armed = true;
      setDragging(true);
    }
    // Shift may change during a drag, which then goes on from the current value.
    if (e.shiftKey !== current.fine) {
      current.fine = e.shiftKey;
      current.start = shown;
      current.originY = e.clientY;
    }
    const slow = current.fine && !fineByAmount && !turn ? 10 : 1;
    const steps = Math.trunc(travel(e, current) / (STEP_PX * slow));
    move(stepped(current.start, steps, current.fine));
  };
  const onPointerEnd = (e: ReactPointerEvent<HTMLSpanElement>) => {
    const current = drag.current;
    if (!current || current.pointerId !== e.pointerId) return;
    drag.current = null;
    setDragging(false);
    if (current.armed) finish(draft);
  };

  const startTyping = () => {
    if (still) return;
    setDraft(null);
    setTyped(printed(value));
  };
  const onKeyDown = (e: ReactKeyboardEvent<HTMLSpanElement>) => {
    if (still) return;
    if (e.key === 'Enter') {
      e.preventDefault();
      startTyping();
      return;
    }
    if (NUMBER_KEY.test(e.key) && !e.ctrlKey && !e.metaKey && !e.altKey) {
      e.preventDefault();
      e.stopPropagation();
      begunByKey.current = true;
      setDraft(null);
      setTyped(e.key);
      return;
    }
    if (e.key !== 'ArrowUp' && e.key !== 'ArrowDown') return;
    e.preventDefault();
    e.stopPropagation();
    move(stepped(shown, e.key === 'ArrowUp' ? 1 : -1, e.shiftKey));
    keyGesture.moved();
  };

  const commitTyped = (text: string) => {
    setTyped(null);
    onTypingEnd?.();
    if (cancelled.current) {
      cancelled.current = false;
      return;
    }
    if (text.trim() === printed(value)) return;
    const n = parse(text);
    if (n === null) {
      onUnparsedText?.(text);
      return;
    }
    const next = fit(n, false);
    if (next === value) return;
    onChange(next);
    onChangeEnd?.();
  };

  const formClass = form === 'well' ? null : `number-field--${form}`;
  const degree = unit === '°';
  // What surrounds the number stays while typing, so it does not move.
  const before = (
    <>
      {partName ? <span className="number-field-part-name">{partName}</span> : null}
      {swatch ? <ColorSwatch className="number-field-swatch" color={swatch(shown)} /> : null}
    </>
  );
  if (typed !== null || (typingAtOnce && !still)) {
    return (
      <span className={cx('number-field', 'is-typing', formClass, className)}>
        {before}
        <input
          ref={typedRef}
          className="number-field-input"
          aria-label={ariaLabel}
          value={typed ?? printed(value)}
          autoFocus
          spellCheck={false}
          autoComplete="off"
          inputMode="decimal"
          onFocus={(e) => {
            const { value: text } = e.currentTarget;
            e.currentTarget.setSelectionRange(begunByKey.current ? text.length : 0, text.length);
            begunByKey.current = false;
          }}
          onPointerDown={(e) => e.stopPropagation()}
          onDoubleClick={(e) => e.stopPropagation()}
          onChange={(e) => setTyped(e.target.value)}
          onBlur={(e) => {
            commitTyped(e.currentTarget.value);
            if (refocus.current && !typingAtOnce) {
              requestAnimationFrame(() => fieldRef.current?.focus());
            }
            refocus.current = false;
          }}
          onKeyDown={(e) => {
            e.stopPropagation();
            if (e.key === 'Enter') {
              refocus.current = true;
              e.currentTarget.blur();
            }
            if (e.key === 'Escape') {
              cancelled.current = true;
              refocus.current = true;
              e.currentTarget.blur();
            }
          }}
        />
        {unit && !typingAtOnce ? (
          <small className={cx('number-field-unit', degree && 'is-degree')}>{unit}</small>
        ) : null}
      </span>
    );
  }

  const figure = printed(shown);
  return (
    <span
      ref={fieldRef}
      className={cx(
        'number-field',
        formClass,
        dragging && 'is-dragged',
        locked && 'is-locked',
        inactive && 'is-inactive',
        className,
      )}
      role="spinbutton"
      tabIndex={still ? -1 : 0}
      aria-label={ariaLabel}
      aria-valuenow={shown}
      aria-valuemin={min}
      aria-valuemax={max}
      aria-valuetext={unit && !degree ? `${figure} ${unit}` : `${figure}${unit ?? ''}`}
      aria-readonly={still || undefined}
      title={title}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={onPointerEnd}
      onPointerCancel={onPointerEnd}
      onDoubleClick={(e) => {
        e.stopPropagation();
        startTyping();
      }}
      onKeyDown={onKeyDown}
      onKeyUp={keyGesture.onKeyUp}
      onBlur={keyGesture.onBlur}
    >
      {before}
      <span className="shortens">
        {figure}
        {degree ? unit : null}
      </span>
      {unit && !degree ? <small className="number-field-unit">{unit}</small> : null}
    </span>
  );
}
