import { passedDragThreshold } from '../../lib/dragThreshold';

/**
 * Waits until a press becomes a click or a drag, and returns how to stop waiting. The window listens and the
 * pointer is not captured, because the drag leaves the stage or the list and the group under the pointer must get its
 * events.
 */
export function clickOrCarry(
  press: PointerEvent,
  { onClick, onCarry }: { onClick?: () => void; onCarry: () => void },
): () => void {
  const onMove = (event: PointerEvent) => {
    if (!passedDragThreshold(event.clientX - press.clientX, event.clientY - press.clientY)) return;
    stop();
    onCarry();
  };
  const onUp = () => {
    stop();
    onClick?.();
  };
  const stop = () => {
    window.removeEventListener('pointermove', onMove);
    window.removeEventListener('pointerup', onUp);
  };
  window.addEventListener('pointermove', onMove);
  window.addEventListener('pointerup', onUp);
  return stop;
}
