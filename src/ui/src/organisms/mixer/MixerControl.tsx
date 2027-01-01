import { useState, type ReactNode, type SyntheticEvent } from 'react';
import { ContextMenu, type ContextMenuItem } from '../../molecules/ContextMenu';

export interface MixerReset {
  onSelect: () => void;
  /** The value is neutral already. */
  disabled: boolean;
}

/**
 * Whether Alt was held at the last input. Shared by all controls, because one hand moves only one at a time.
 */
let altOfLastInput = false;

const noteAlt = (e: SyntheticEvent) => {
  const native = e.nativeEvent as Partial<MouseEvent & KeyboardEvent>;
  altOfLastInput = native.altKey === true;
};

const altHeld = () => altOfLastInput;

/**
 * Adds the menu with `Reset` and `Reset All` to a control of the mixer. `altHeld` tells the control whether
 * Alt was held at the press; the wrapper sees the event first.
 */
export function MixerControl({
  reset,
  resetAll,
  gesture,
  title,
  tour,
  children,
}: {
  reset: MixerReset;
  /** Missing on the master strip. */
  resetAll?: MixerReset;
  /** Shown in the menu. */
  gesture?: 'double-click';
  title?: string;
  /** Its name for the tour, as `data-tour`. */
  tour?: string;
  children: (altHeld: () => boolean) => ReactNode;
}) {
  const [menuAt, setMenuAt] = useState<{ x: number; y: number } | null>(null);
  const items: ContextMenuItem[] = [
    {
      label: 'Reset',
      detail: gesture === 'double-click' ? 'Double-click' : undefined,
      ...reset,
    },
  ];
  if (resetAll) {
    items.push({
      label: 'Reset All',
      detail: gesture === 'double-click' ? 'Alt+Double-click' : undefined,
      ...resetAll,
    });
  }
  return (
    <span
      className="mixer-control"
      title={title}
      data-tour={tour}
      onPointerDownCapture={noteAlt}
      onPointerMoveCapture={noteAlt}
      onClickCapture={noteAlt}
      onDoubleClickCapture={noteAlt}
      onKeyDownCapture={noteAlt}
      onContextMenu={(e) => {
        // The menu of the group stays for the rest of the strip.
        e.preventDefault();
        e.stopPropagation();
        setMenuAt({ x: e.clientX, y: e.clientY });
      }}
    >
      {children(altHeld)}
      {menuAt ? (
        <ContextMenu x={menuAt.x} y={menuAt.y} items={items} onClose={() => setMenuAt(null)} />
      ) : null}
    </span>
  );
}
