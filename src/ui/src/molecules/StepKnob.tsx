import { useRef, useState, type KeyboardEvent, type PointerEvent } from 'react';
import { cx } from '../lib/cx';
import { KnobFace, type KnobFaceShape } from '../atoms/KnobFace';
import { useKeyGesture } from '../hooks/useKeyGesture';

/** Pointer travel per step. */
const DRAG_STEP_PX = 12;

/**
 * A knob that turns in whole steps, by dragging or with the arrow keys. The caller knows the value and the
 * face; the knob only reports steps. A double-click calls `onReset`.
 */
export function StepKnob({
  face,
  valueText,
  accent,
  small = false,
  ariaLabel,
  onStep,
  onStepEnd,
  onReset,
}: {
  face: KnobFaceShape;
  /** For screen readers. */
  valueText: string;
  /** The color of the track. Neutral when omitted. */
  accent?: string;
  /** For the compact mixer. */
  small?: boolean;
  ariaLabel?: string;
  /** Whole steps since the last call, negative for down. */
  onStep: (steps: number) => void;
  /** After a drag or an arrow key. */
  onStepEnd?: () => void;
  /** On a double-click. */
  onReset?: () => void;
}) {
  /** `moved` tells a drag from a click. */
  const drag = useRef<{
    x: number;
    y: number;
    pointerId: number;
    turned: number;
    moved: boolean;
  } | null>(null);
  const [held, setHeld] = useState(false);
  const keyGesture = useKeyGesture(onStepEnd);

  const onPointerDown = (e: PointerEvent<HTMLDivElement>) => {
    if (e.button !== 0) return;
    e.preventDefault();
    e.stopPropagation();
    e.currentTarget.setPointerCapture(e.pointerId);
    e.currentTarget.focus({ focusVisible: false });
    drag.current = { x: e.clientX, y: e.clientY, pointerId: e.pointerId, turned: 0, moved: false };
    setHeld(true);
  };
  const onPointerMove = (e: PointerEvent<HTMLDivElement>) => {
    const d = drag.current;
    if (!d || d.pointerId !== e.pointerId) return;
    const travel = d.y - e.clientY + (e.clientX - d.x);
    const turned = Math.trunc(travel / DRAG_STEP_PX);
    if (turned === d.turned) return;
    const steps = turned - d.turned;
    d.turned = turned;
    d.moved = true;
    onStep(steps);
  };
  const end = () => {
    if (drag.current?.moved) onStepEnd?.();
    drag.current = null;
    setHeld(false);
  };
  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    const up = e.key === 'ArrowUp' || e.key === 'ArrowRight';
    const down = e.key === 'ArrowDown' || e.key === 'ArrowLeft';
    if (!up && !down) return;
    e.preventDefault();
    e.stopPropagation();
    onStep(up ? 1 : -1);
    keyGesture.moved();
  };

  return (
    <div
      className={cx('knob', held && 'is-held')}
      style={accent ? { ['--knob-accent' as string]: accent } : undefined}
    >
      <div
        className={cx('knob-dial', small && 'is-small')}
        role="spinbutton"
        tabIndex={0}
        aria-label={ariaLabel}
        aria-valuetext={valueText}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={end}
        onPointerCancel={end}
        onKeyDown={onKeyDown}
        onKeyUp={keyGesture.onKeyUp}
        onBlur={keyGesture.onBlur}
        onDoubleClick={(e) => {
          if (!onReset) return;
          e.stopPropagation();
          e.preventDefault();
          onReset();
        }}
      >
        <KnobFace face={face} small={small} />
      </div>
    </div>
  );
}
