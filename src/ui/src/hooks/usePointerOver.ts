import { useEffect, useState, type RefObject } from 'react';

/**
 * Whether the pointer is over the element. It does not change during a drag. On a touch screen a tap counts
 * as over until the next touch elsewhere.
 */
export function usePointerOver(ref: RefObject<HTMLElement | null>): boolean {
  const [over, setOver] = useState(false);
  useEffect(() => {
    const element = ref.current;
    if (!element) return;
    const holds = (target: EventTarget | null) =>
      target instanceof Node && element.contains(target);
    const isTouch = (e: Event) => e instanceof PointerEvent && e.pointerType === 'touch';
    const listening = new AbortController();
    const { signal } = listening;
    const cross = (e: PointerEvent) => {
      if (!isTouch(e) && e.buttons === 0) setOver(e.type === 'pointerenter');
    };
    element.addEventListener('pointerenter', cross, { signal });
    element.addEventListener('pointerleave', cross, { signal });
    // By the position, because an element that captured the pointer still gets the event.
    const letGo = (e: PointerEvent) => {
      if (isTouch(e) || e.buttons !== 0) return;
      setOver(holds(document.elementFromPoint(e.clientX, e.clientY)));
    };
    document.addEventListener('pointerup', letGo, { capture: true, signal });
    // On the click, not on the press, so a button that appears does not take the same tap.
    const tap = (e: MouseEvent) => {
      if (isTouch(e)) setOver(true);
    };
    element.addEventListener('click', tap, { capture: true, signal });
    const touchBeside = (e: PointerEvent) => {
      if (isTouch(e) && !holds(e.target)) setOver(false);
    };
    document.addEventListener('pointerdown', touchBeside, { capture: true, signal });
    return () => listening.abort();
  }, [ref]);
  return over;
}
