import { useLayoutEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import type { KeyCommand } from '../lib/keyCommands';

/** Between button and tooltip, and to the edge of the window. */
const GAP = 6;

/** Below the anchor and centered, or above it if there is no room. */
function placeTooltip(anchor: DOMRect, width: number, height: number) {
  const centered = anchor.left + anchor.width / 2 - width / 2;
  const left = Math.max(GAP, Math.min(centered, window.innerWidth - width - GAP));
  const below = anchor.bottom + GAP;
  const top = below + height + GAP <= window.innerHeight ? below : anchor.top - GAP - height;
  return { left, top: Math.max(GAP, top) };
}

/** The text with an optional shortcut. */
export function TooltipPlate({ text, shortcut }: { text: string; shortcut?: KeyCommand }) {
  return (
    <>
      <span>{text}</span>
      {shortcut && <kbd className="tooltip-key">{shortcut.cap}</kbd>}
    </>
  );
}

/** Floats above everything (see `useHoverTooltip`). */
export function Tooltip({
  anchor,
  text,
  shortcut,
}: {
  anchor: DOMRect;
  text: string;
  shortcut?: KeyCommand;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState<{ left: number; top: number } | null>(null);
  useLayoutEffect(() => {
    const el = ref.current;
    if (el) setPos(placeTooltip(anchor, el.offsetWidth, el.offsetHeight));
  }, [anchor]);
  return createPortal(
    <div
      ref={ref}
      className="tooltip"
      role="tooltip"
      style={pos ? { left: pos.left, top: pos.top } : { visibility: 'hidden' }}
    >
      <TooltipPlate text={text} shortcut={shortcut} />
    </div>,
    document.body,
  );
}
