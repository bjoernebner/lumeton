import {
  useEffect,
  useRef,
  type CSSProperties,
  type PointerEvent as ReactPointerEvent,
} from 'react';
import type { GradientStop } from '../protocol/wireTypes';
import { clamp01 } from '../lib/clamp';
import { cx } from '../lib/cx';
import { passedDragThreshold } from '../lib/dragThreshold';
import { gradientCss } from '../lib/gradientColors';
import { hsCss } from '../lib/hsCss';
import { percentOfShare } from '../lib/readUnits';
import { useKeyGesture } from '../hooks/useKeyGesture';

/** Two stops on one spot lean apart by this much, so both can be grabbed. */
const TWIN_LEAN_PX = 5.5;
/** Room at each end, so a flag at 0 or 1 is not cut off. */
const END_INSET_PX = 5;

/**
 * The stops of a gradient: a bar with a flag per stop. A press on a flag selects it and a drag moves it; a
 * press on the bar selects the nearest one. The arrow keys move the selected stop by 1 % (Shift 10 %), Delete
 * removes it and must not reach the graph, where it would remove the node.
 */
export function GradientStopBar({
  stops,
  selected,
  onSelect,
  onMove,
  onMoveEnd,
  onRemove,
}: {
  /** Sorted by position. */
  stops: readonly GradientStop[];
  selected: number;
  onSelect: (index: number) => void;
  /** Moves the selected stop to `share` (0 to 1). */
  onMove: (share: number) => void;
  onMoveEnd: () => void;
  /** Removes the selected stop, if the gradient may lose one. */
  onRemove: () => void;
}) {
  const rootRef = useRef<HTMLDivElement>(null);
  const flagRefs = useRef<(HTMLSpanElement | null)[]>([]);

  // The focus follows the selection, so Delete can be pressed again.
  useEffect(() => {
    const root = rootRef.current;
    if (!root || !root.contains(document.activeElement)) return;
    flagRefs.current[selected]?.focus();
  }, [selected, stops.length]);
  const press = useRef<{ x: number; y: number; dragging: boolean } | null>(null);
  const keyGesture = useKeyGesture(onMoveEnd);

  const shareAt = (clientX: number) => {
    const rect = rootRef.current?.getBoundingClientRect();
    if (!rect || rect.width <= 2 * END_INSET_PX) return 0;
    return clamp01((clientX - rect.left - END_INSET_PX) / (rect.width - 2 * END_INSET_PX));
  };

  const onFlagPointerDown = (index: number, e: ReactPointerEvent<HTMLSpanElement>) => {
    if (e.button !== 0) return;
    e.preventDefault();
    e.stopPropagation();
    e.currentTarget.focus();
    // On the bar, because the flag under the pointer may change while the stops reorder.
    rootRef.current?.setPointerCapture(e.pointerId);
    press.current = { x: e.clientX, y: e.clientY, dragging: false };
    onSelect(index);
  };

  const onPointerMove = (e: ReactPointerEvent<HTMLDivElement>) => {
    const held = press.current;
    if (!held || !e.currentTarget.hasPointerCapture(e.pointerId)) return;
    if (!held.dragging && !passedDragThreshold(e.clientX - held.x, e.clientY - held.y)) return;
    held.dragging = true;
    onMove(shareAt(e.clientX));
  };

  const onPointerUp = (e: ReactPointerEvent<HTMLDivElement>) => {
    if (!e.currentTarget.hasPointerCapture(e.pointerId)) return;
    e.currentTarget.releasePointerCapture(e.pointerId);
    const dragged = press.current?.dragging ?? false;
    press.current = null;
    if (dragged) onMoveEnd();
  };

  const onBarPointerDown = (e: ReactPointerEvent<HTMLDivElement>) => {
    if (e.button !== 0) return;
    e.stopPropagation();
    const share = shareAt(e.clientX);
    let nearest = 0;
    stops.forEach((stop, index) => {
      const distance = Math.abs(stop.position - share);
      const best = Math.abs((stops[nearest]?.position ?? 0) - share);
      if (distance < best) nearest = index;
    });
    onSelect(nearest);
  };

  return (
    <div
      ref={rootRef}
      className="gradient-stop-bar"
      onPointerMove={onPointerMove}
      onPointerUp={onPointerUp}
      onPointerCancel={onPointerUp}
    >
      <div
        className="gradient-stop-bar-colors"
        style={{ background: gradientCss(stops) }}
        onPointerDown={onBarPointerDown}
      />
      {stops.map((stop, index) => {
        const twin = stops.findIndex(
          (other, at) => at !== index && other.position === stop.position,
        );
        const lean = twin < 0 ? 0 : index < twin ? -TWIN_LEAN_PX : TWIN_LEAN_PX;
        const style = {
          ['--stop-share' as string]: String(stop.position),
          ['--stop-lean' as string]: `${lean}px`,
        } as CSSProperties;
        const on = index === selected;
        return (
          <span
            key={index}
            ref={(element) => {
              flagRefs.current[index] = element;
            }}
            role="slider"
            tabIndex={on ? 0 : -1}
            aria-label={`Stop ${index + 1}`}
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={Math.round(percentOfShare(stop.position))}
            className={cx('gradient-stop-flag', on && 'is-selected')}
            style={style}
            onPointerDown={(e) => onFlagPointerDown(index, e)}
            onKeyDown={(e) => {
              if (e.key === 'Delete' || e.key === 'Backspace') {
                e.preventDefault();
                e.stopPropagation();
                onRemove();
                return;
              }
              const step = (e.shiftKey ? 10 : 1) / 100;
              const share = stop.position;
              const next =
                e.key === 'ArrowLeft' ? share - step : e.key === 'ArrowRight' ? share + step : null;
              if (next === null) return;
              e.preventDefault();
              onMove(clamp01(next));
              keyGesture.moved();
            }}
            onKeyUp={keyGesture.onKeyUp}
            onBlur={keyGesture.onBlur}
          >
            <svg width="11" height="14" viewBox="0 0 11 14" aria-hidden>
              <path d="M5.5 .8 L10.2 5 V13.2 H.8 V5 Z" fill={hsCss(stop)} />
            </svg>
          </span>
        );
      })}
    </div>
  );
}
