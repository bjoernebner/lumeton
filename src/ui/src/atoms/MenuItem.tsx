import type { ReactNode } from 'react';
import type { EditKey } from '../lib/keyCommands';

/** An entry of a floating menu. The right edge shows the shortcut or `detail`. */
export function MenuItem({
  role = 'menuitem',
  checked,
  title,
  disabled,
  shortcut,
  detail,
  onSelect,
  children,
}: {
  /** `menuitemcheckbox` together with `checked`. */
  role?: 'menuitem' | 'menuitemcheckbox';
  checked?: boolean;
  title?: string;
  disabled?: boolean;
  shortcut?: EditKey;
  /** A word at the right edge in place of a shortcut. */
  detail?: string;
  onSelect: () => void;
  children: ReactNode;
}) {
  const trailing = shortcut?.cap ?? detail;
  return (
    <button
      type="button"
      role={role}
      aria-checked={checked}
      className="menu-item"
      title={title}
      disabled={disabled}
      onClick={onSelect}
    >
      {trailing ? (
        <span className="menu-item-line">
          <span className="menu-item-label shortens">{children}</span>
          <span className="menu-item-trailing">{trailing}</span>
        </span>
      ) : (
        children
      )}
    </button>
  );
}
