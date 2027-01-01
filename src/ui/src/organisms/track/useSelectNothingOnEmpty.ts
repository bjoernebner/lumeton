import { useRef, type MouseEvent, type PointerEvent } from 'react';
import { passedDragThreshold } from '../../lib/dragThreshold';
import { useUiStore } from '../../state/uiStore';

/**
 * Handlers that clear the selection on a click on empty space. The press must begin there too, so a drag that
 * ends on empty space or a click out of a portaled menu does not count.
 */
export function useSelectNothingOnEmpty(
  isEmpty: (target: Element, surface: HTMLElement) => boolean,
) {
  const select = useUiStore((s) => s.select);
  const pressedAt = useRef<{ x: number; y: number } | null>(null);
  const onEmpty = (target: EventTarget, surface: HTMLElement) =>
    target instanceof Element && surface.contains(target) && isEmpty(target, surface);
  return {
    // In the capture phase, because keys and knobs stop their pointer events.
    onPointerDownCapture: (e: PointerEvent<HTMLElement>) => {
      pressedAt.current =
        e.button === 0 && onEmpty(e.target, e.currentTarget)
          ? { x: e.clientX, y: e.clientY }
          : null;
    },
    onClick: (e: MouseEvent<HTMLElement>) => {
      const at = pressedAt.current;
      pressedAt.current = null;
      if (!at || !onEmpty(e.target, e.currentTarget)) return;
      if (passedDragThreshold(e.clientX - at.x, e.clientY - at.y)) return;
      select(null);
    },
  };
}
