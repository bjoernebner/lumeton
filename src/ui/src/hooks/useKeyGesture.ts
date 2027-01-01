import { useRef } from 'react';

/** Turns a held key into one gesture, and so into one undo step. It ends on release or blur. */
export function useKeyGesture(onChangeEnd: (() => void) | undefined) {
  const held = useRef(false);
  const end = () => {
    if (!held.current) return;
    held.current = false;
    onChangeEnd?.();
  };
  return {
    /** A key changed the value. */
    moved: () => {
      held.current = true;
    },
    onKeyUp: end,
    onBlur: end,
  };
}
