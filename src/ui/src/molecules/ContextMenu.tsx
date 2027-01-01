import { Fragment, type ReactNode } from 'react';
import type { AccentColor } from '../protocol/wireTypes';
import type { EditKey } from '../lib/keyCommands';
import { ACCENT_PALETTE } from '../theme/colorPalette';
import { MenuItem } from '../atoms/MenuItem';
import { MenuRule } from '../atoms/MenuRule';
import { PaletteGrid } from '../atoms/PaletteGrid';
import { FloatingMenu } from './FloatingMenu';

export type ContextMenuItem = {
  label: string;
  onSelect: () => void;
  disabled?: boolean;
  /** On a disabled item the reason. */
  title?: string;
  icon?: ReactNode;
  /** On or off; all items then keep a column for the check mark. */
  checked?: boolean;
  /** Draws a line above the entry. */
  startsPart?: boolean;
  /** Deleting entries come last, after a line. */
  deletes?: boolean;
  /** Only a key that works in the same place. */
  shortcut?: EditKey;
  /** At the right edge, e.g. what the entry gives. */
  detail?: string;
  /** A line under the entry that says why it is disabled. */
  note?: string;
};

/**
 * A right-click menu. Rendered into the body, because a filter or transform on a parent would break its fixed
 * position.
 */
export function ContextMenu({
  x,
  y,
  heading,
  items,
  color,
  onClose,
}: {
  x: number;
  y: number;
  /** The file whose contents the entries name. Long names then end in `…`. */
  heading?: string;
  items: readonly ContextMenuItem[];
  /** A grid of colors at the top. */
  color?: { value: AccentColor; onPick: (accent: AccentColor) => void };
  onClose: () => void;
}) {
  const checks = items.some((item) => item.checked !== undefined);
  let firstDeleting = items.length;
  while (firstDeleting > 0 && items[firstDeleting - 1]?.deletes) firstDeleting -= 1;
  return (
    <FloatingMenu x={x} y={y} className="context-menu" onClose={onClose}>
      {color ? (
        <div className="context-menu-colors" role="group" aria-label="Color">
          <PaletteGrid
            cells={ACCENT_PALETTE}
            value={color.value}
            role="menuitemradio"
            onPick={(accent) => {
              color.onPick(accent);
              onClose();
            }}
          />
        </div>
      ) : null}
      {heading === undefined ? null : (
        <div className="context-menu-heading shortens" title={heading}>
          {heading}
        </div>
      )}
      {items.map((item, index) => (
        <Fragment key={index}>
          {(index === 0 && color) || (index > 0 && (index === firstDeleting || item.startsPart)) ? (
            <MenuRule />
          ) : null}
          <MenuItem
            disabled={item.disabled}
            title={item.title ?? (heading === undefined ? undefined : item.label)}
            shortcut={item.shortcut}
            detail={item.detail}
            onSelect={() => {
              item.onSelect();
              onClose();
            }}
          >
            {checks || item.icon ? (
              <span className="context-menu-entry">
                {checks ? (
                  <span className="context-menu-check">{item.checked ? '✓' : ''}</span>
                ) : null}
                {item.icon}
                <span className="shortens">{item.label}</span>
              </span>
            ) : (
              item.label
            )}
          </MenuItem>
          {item.note ? <div className="context-menu-note">{item.note}</div> : null}
        </Fragment>
      ))}
    </FloatingMenu>
  );
}
