import { useEffect, useEffectEvent, type RefObject } from 'react';

/**
 * Wheel travel per step. A mouse wheel sends at least this much per notch, a touchpad many small events that
 * add up.
 */
const STEP_PX = 50;

export interface SteppedWindow {
  start: number;
  lastStart: number;
  setStart: (start: number) => void;
}

/**
 * Moves a window by one place per notch of the wheel. Shift or a sideways swipe moves `across`, or `upright`
 * if there is no `across`. The listener is not passive, so the view around it does not scroll as long as the
 * window can move.
 */
export function useWheelSteps(
  ref: RefObject<HTMLElement | null>,
  upright: SteppedWindow | null,
  across: SteppedWindow | null = null,
): void {
  const windowOf = useEffectEvent((sideways: boolean) => {
    const shown = sideways ? (across ?? upright) : upright;
    return shown && shown.lastStart >= 1 ? shown : null;
  });
  const step = useEffectEvent((sideways: boolean, dir: 1 | -1) => {
    const shown = windowOf(sideways);
    if (!shown) return;
    const next = Math.min(shown.lastStart, Math.max(0, shown.start + dir));
    if (next !== shown.start) shown.setStart(next);
  });

  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    let travel = 0;
    let travelSideways = false;
    const onWheel = (e: WheelEvent) => {
      // With Shift some systems already report the travel as deltaX.
      const sideways = e.shiftKey || Math.abs(e.deltaX) > Math.abs(e.deltaY);
      if (!windowOf(sideways)) return;
      e.preventDefault();
      // The inner one of two nested windows gets the wheel.
      e.stopPropagation();
      const delta = Math.abs(e.deltaY) >= Math.abs(e.deltaX) ? e.deltaY : e.deltaX;
      if (delta === 0) return;
      if (sideways !== travelSideways) {
        travel = 0;
        travelSideways = sideways;
      }
      // Lines and pages (deltaMode 1 and 2) come from a notched wheel too.
      if (e.deltaMode !== WheelEvent.DOM_DELTA_PIXEL || Math.abs(delta) >= STEP_PX) {
        travel = 0;
        step(sideways, delta > 0 ? 1 : -1);
        return;
      }
      travel = Math.sign(travel) === Math.sign(delta) ? travel + delta : delta;
      if (Math.abs(travel) < STEP_PX) return;
      step(sideways, travel > 0 ? 1 : -1);
      travel = 0;
    };
    el.addEventListener('wheel', onWheel, { passive: false });
    return () => el.removeEventListener('wheel', onWheel);
  }, [ref]);
}
