import { useRef, useState } from 'react';

/**
 * The open state of a popover below its trigger. Put `anchorRef` on the trigger and into the `ignoreRefs` of
 * the FloatingMenu, so a click on it does not count as outside.
 */
export function useAnchoredPopover<T extends HTMLElement>() {
  const anchorRef = useRef<T>(null);
  const [anchor, setAnchor] = useState<DOMRect | null>(null);
  return {
    anchorRef,
    /** The rectangle of the trigger while open, else null. */
    anchor,
    openAt: (trigger: Element) => setAnchor(trigger.getBoundingClientRect()),
    toggleAt: (trigger: Element) =>
      setAnchor((open) => (open ? null : trigger.getBoundingClientRect())),
    close: () => setAnchor(null),
  };
}
