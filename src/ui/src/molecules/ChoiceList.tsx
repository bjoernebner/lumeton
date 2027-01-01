import { useId, type ReactNode } from 'react';
import { NameWithSuffix } from '../atoms/NameWithSuffix';
import { useAnchoredPopover } from '../hooks/useAnchoredPopover';
import { cx } from '../lib/cx';
import { FloatingMenu } from './FloatingMenu';

/**
 * A key with the name of the chosen object that opens a list to choose, add and edit. Unlike in `SelectInput`
 * the caller renders the list. A click away closes it, after committing an open name field. The list opens
 * above the key if there is no room below.
 */
export function ChoiceList({
  name,
  number,
  title,
  ariaLabel,
  className,
  children,
}: {
  name: string;
  /** `siblingNumbers` */
  number?: number | null;
  title: string;
  ariaLabel: string;
  className?: string;
  /** `close` closes the list after a pick. */
  children: (close: () => void) => ReactNode;
}) {
  const listId = useId();
  const { anchorRef, anchor, toggleAt, close } = useAnchoredPopover<HTMLButtonElement>();
  const closeCommitting = () => {
    const focused = document.activeElement;
    if (focused instanceof HTMLElement && document.getElementById(listId)?.contains(focused)) {
      focused.blur();
    }
    close();
  };
  return (
    <div className={cx('select-input', 'is-key', 'choice-list', anchor && 'is-open', className)}>
      <button
        ref={anchorRef}
        type="button"
        className="select-input-trigger"
        title={title}
        aria-label={ariaLabel}
        aria-haspopup="menu"
        aria-expanded={anchor !== null}
        onClick={(e) => toggleAt(e.currentTarget)}
      >
        <NameWithSuffix className="select-input-label shortens" name={name} number={number} />
      </button>
      {anchor ? (
        <FloatingMenu
          x={anchor.left}
          y={anchor.bottom + 2}
          above={anchor.top}
          className="context-menu choice-list-menu"
          id={listId}
          ariaLabel={ariaLabel}
          onClose={closeCommitting}
          onEscape={() => {
            close();
            anchorRef.current?.focus();
          }}
          ignoreRefs={[anchorRef]}
          style={{ minWidth: Math.max(anchor.width, 200) }}
        >
          {children(close)}
        </FloatingMenu>
      ) : null}
    </div>
  );
}

/** In a column that every row keeps. */
export function ChoiceMark({ chosen }: { chosen: boolean }) {
  return <span className="choice-list-mark">{chosen ? '✓' : ''}</span>;
}
