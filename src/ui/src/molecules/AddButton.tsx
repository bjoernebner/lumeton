import { useRef, useState } from 'react';
import { Button } from '../atoms/Button';
import { ContextMenu, type ContextMenuItem } from './ContextMenu';

export type AddAction = { add: () => void } | { items: readonly ContextMenuItem[] };

/**
 * A second menu that an entry of the first one leads to, e.g. for the DMX mode of a type. Closing it adds
 * nothing.
 */
export type AddChoice = {
  /** Printed above the entries. */
  heading: string;
  items: readonly ContextMenuItem[];
  onClose: () => void;
};

/** The `+` in the head of a list. The tooltip says what it adds, or why it is `disabled`. */
export function AddButton({
  title,
  action,
  choice,
  disabled = false,
}: {
  title: string;
  action: AddAction;
  choice?: AddChoice | null;
  disabled?: boolean;
}) {
  const anchor = useRef<HTMLSpanElement>(null);
  const [menu, setMenu] = useState<{ x: number; y: number } | null>(null);
  // The choice opens where the menu was.
  const [place, setPlace] = useState<{ x: number; y: number } | null>(null);
  return (
    <span className="add-button" ref={anchor}>
      <Button
        look="tiny"
        title={title}
        disabled={disabled}
        onClick={() => {
          if ('add' in action) {
            action.add();
            return;
          }
          // Below the button; the menu keeps itself on the screen.
          const box = anchor.current?.getBoundingClientRect();
          if (!box) return;
          const below = { x: box.right, y: box.bottom };
          setMenu(below);
          setPlace(below);
        }}
      >
        +
      </Button>
      {menu && 'items' in action ? (
        <ContextMenu x={menu.x} y={menu.y} items={action.items} onClose={() => setMenu(null)} />
      ) : null}
      {choice && place ? (
        <ContextMenu
          x={place.x}
          y={place.y}
          heading={choice.heading}
          items={choice.items}
          onClose={choice.onClose}
        />
      ) : null}
    </span>
  );
}
