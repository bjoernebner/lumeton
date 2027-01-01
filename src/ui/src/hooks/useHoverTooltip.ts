import { useEffect, useRef, useState, type PointerEvent as ReactPointerEvent } from 'react';

/** Long enough that moving across a row of buttons shows nothing. */
const SHOW_DELAY_MS = 600;

let lastPress: { x: number; y: number } | null = null;

/**
 * Shows a tooltip after the pointer has rested on an element. An element that comes to lie under the pointer
 * because a press moved the layout shows none. `anchor` is the rectangle of the element while the tooltip
 * shows; put `handlers` on the element.
 */
export function useHoverTooltip(enabled: boolean) {
  const [anchor, setAnchor] = useState<DOMRect | null>(null);
  const timer = useRef<number | undefined>(undefined);
  useEffect(() => () => window.clearTimeout(timer.current), []);

  const hide = () => {
    window.clearTimeout(timer.current);
    setAnchor(null);
  };
  return {
    anchor: enabled ? anchor : null,
    handlers: {
      onPointerEnter: (e: ReactPointerEvent<HTMLElement>) => {
        if (!enabled || e.pointerType === 'touch') return;
        if (e.clientX === lastPress?.x && e.clientY === lastPress.y) return;
        const el = e.currentTarget;
        window.clearTimeout(timer.current);
        timer.current = window.setTimeout(
          () => setAnchor(el.getBoundingClientRect()),
          SHOW_DELAY_MS,
        );
      },
      onPointerLeave: hide,
      onPointerDown: (e: ReactPointerEvent<HTMLElement>) => {
        lastPress = { x: e.clientX, y: e.clientY };
        hide();
      },
    },
  };
}
