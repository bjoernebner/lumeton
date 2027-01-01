import type { ReactNode } from 'react';
import type { KeyCommand } from '../lib/keyCommands';
import { cx } from '../lib/cx';
import { useHoverTooltip } from '../hooks/useHoverTooltip';
import { Tooltip } from './Tooltip';

/**
 * `text`: a small word (`start`, `fit`). `icon`: a square glyph in the Transport. `tiny`: a small glyph (+,
 * ×, ▾). `field`: a key joined to the right end of a field.
 */
export type ButtonLook = 'text' | 'icon' | 'tiny' | 'field';

const LOOK_CLASS: Record<ButtonLook, string> = {
  text: 'button-text',
  icon: 'button-icon',
  tiny: 'button-tiny',
  field: 'button-field-key',
};

/**
 * Every button in the app. It stops pointer and click events, so the row or lane around it does not react.
 * Without a `look` the caller's class styles it. `pressed` makes it a toggle, `expanded` a disclosure.
 */
export function Button({
  look,
  title,
  shortcut,
  label,
  pressed,
  expanded,
  disabled,
  className,
  onClick,
  children,
}: {
  look?: ButtonLook;
  title?: string;
  shortcut?: KeyCommand;
  /** For a button whose content does not say what it does. */
  label?: string;
  pressed?: boolean;
  expanded?: boolean;
  disabled?: boolean;
  className?: string;
  onClick: () => void;
  children: ReactNode;
}) {
  const tooltip = useHoverTooltip(title !== undefined);
  return (
    <button
      type="button"
      className={cx(look && LOOK_CLASS[look], pressed && 'is-on', className)}
      aria-label={label ?? title}
      aria-keyshortcuts={shortcut?.cap}
      aria-pressed={pressed}
      aria-expanded={expanded}
      disabled={disabled}
      onPointerEnter={tooltip.handlers.onPointerEnter}
      onPointerLeave={tooltip.handlers.onPointerLeave}
      onPointerDown={(e) => {
        e.stopPropagation();
        tooltip.handlers.onPointerDown(e);
      }}
      onClick={(e) => {
        e.stopPropagation();
        const key = e.currentTarget;
        onClick();
        // Otherwise Chromium would show the focus ring at the next key press, e.g. Space for play. Keyboard
        // focus stays.
        if (e.detail > 0 && document.activeElement === key) key.blur();
      }}
    >
      {children}
      {tooltip.anchor && title && (
        <Tooltip anchor={tooltip.anchor} text={title} shortcut={shortcut} />
      )}
    </button>
  );
}
