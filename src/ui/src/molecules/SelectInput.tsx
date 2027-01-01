import { useEffect, useId, useRef, type ReactNode } from 'react';
import { NameWithSuffix } from '../atoms/NameWithSuffix';
import { cx } from '../lib/cx';
import { ShortcutLayer, useShortcut } from '../keyboard/shortcuts';
import { FloatingMenu } from './FloatingMenu';
import { NameLink } from './NameLink';
import { useAnchoredPopover } from '../hooks/useAnchoredPopover';

export interface SelectOption {
  value: string;
  label: string;
  /** Tells the label from siblings of the same name (`siblingNumbers`). */
  number?: number;
  /** Follows the label after ` · `, e.g. `Color · hue`. */
  suffix?: string;
  icon?: ReactNode;
  /** A faint word at the end of the row in the list, e.g. what the option belongs to. */
  hint?: string;
  /** Draws a line above the row in the list. */
  startsPart?: boolean;
  /** The tooltip in the list. */
  title?: string;
  /** Cannot be picked; says why the list has nothing more (`no MIDI input found`). */
  inactive?: boolean;
}

/** The options that can be picked, in screen order. */
function listOptions(listId: string): HTMLElement[] {
  const list = document.getElementById(listId);
  return list ? [...list.querySelectorAll<HTMLElement>('[role="option"]:not(:disabled)')] : [];
}

/** Leads to where the picked option is edited. */
export interface SelectLink {
  /** `Open <Name> in <place>`. */
  title: string;
  onOpen: () => void;
}

/**
 * The dropdown of the app. Not a native `<select>`, because the native popup on Linux does not match the app.
 * The keys work as in a native one: the arrow keys, Home, End, Enter, Space, Escape and Tab. With `link` the
 * name of the picked option opens the object and only the `▾` opens the list.
 */
export function SelectInput({
  value,
  options,
  onChange,
  ariaLabel,
  disabled = false,
  locked = false,
  emphasizeEmpty = false,
  form = 'well',
  lit = false,
  steadyWidth = false,
  link,
}: {
  value: string;
  options: SelectOption[];
  onChange: (v: string) => void;
  ariaLabel?: string;
  disabled?: boolean;
  /** The value follows a curve and cannot be changed. */
  locked?: boolean;
  /** Emphasizes the field while the value is empty. */
  emphasizeEmpty?: boolean;
  /**
   * `well` for forms, `key` for a key on the panel, `cap` for a key at the right end of a field that only
   * shows the icon.
   */
  form?: 'well' | 'key' | 'cap';
  /** A `cap` with an unusual option. */
  lit?: boolean;
  /** As wide as the widest option, so nothing beside it moves. */
  steadyWidth?: boolean;
  link?: SelectLink;
}) {
  const listId = useId();
  const { anchorRef, anchor, toggleAt, close } = useAnchoredPopover<HTMLButtonElement>();
  const linkedRef = useRef<HTMLDivElement>(null);
  const open = anchor !== null;

  const current = options.find((item) => item.value === value);

  const menuWidth = anchor ? Math.max(anchor.width, 120) : 0;

  // The arrow keys start from the current option.
  useEffect(() => {
    if (!open) return;
    const items = listOptions(listId);
    (items.find((item) => item.getAttribute('aria-selected') === 'true') ?? items[0])?.focus();
  }, [open, listId]);

  useShortcut(
    ShortcutLayer.menu,
    (e) => {
      if (e.key === 'Tab') {
        close();
        anchorRef.current?.focus();
        return false;
      }
      const items = listOptions(listId);
      const at = items.findIndex((item) => item === document.activeElement);
      const target: Record<string, number | undefined> = {
        ArrowDown: Math.min(items.length - 1, at + 1),
        ArrowUp: Math.max(0, at - 1),
        Home: 0,
        End: items.length - 1,
      };
      const next = target[e.key];
      if (next === undefined || items.length === 0) return false;
      items[next]?.focus();
      return true;
    },
    { enabled: open },
  );

  const pick = (next: string) => {
    onChange(next);
    close();
    anchorRef.current?.focus();
  };

  const renderItem = (item: SelectOption) => {
    const selected = item.value === value;
    return (
      <button
        key={item.value || item.label}
        type="button"
        role="option"
        aria-selected={selected}
        className={cx(
          'select-input-option',
          selected && 'is-selected',
          item.startsPart && 'starts-part',
          item.inactive && 'is-inactive',
        )}
        title={item.title}
        disabled={item.inactive}
        onClick={() => pick(item.value)}
      >
        {item.icon}
        <NameWithSuffix name={item.label} number={item.number} suffix={item.suffix} />
        {item.hint ? <span className="select-input-hint">{item.hint}</span> : null}
      </button>
    );
  };

  const menu = anchor ? (
    <FloatingMenu
      x={anchor.left}
      y={anchor.bottom + 2}
      above={anchor.top}
      className="select-input-menu"
      role="listbox"
      id={listId}
      ariaLabel={ariaLabel}
      onClose={close}
      onEscape={() => {
        close();
        anchorRef.current?.focus();
      }}
      ignoreRefs={[anchorRef]}
      style={{ minWidth: menuWidth }}
    >
      {options.map(renderItem)}
    </FloatingMenu>
  ) : null;

  if (link && current && form === 'well' && !steadyWidth) {
    const openList = () => {
      if (linkedRef.current) toggleAt(linkedRef.current);
    };
    return (
      <div className={cx('select-input', 'has-link', open && 'is-open', locked && 'is-locked')}>
        <div
          ref={linkedRef}
          className="select-input-linked"
          onKeyDown={(e) => {
            if (locked || open || (e.key !== 'ArrowDown' && e.key !== 'ArrowUp')) return;
            e.preventDefault();
            e.stopPropagation();
            openList();
          }}
        >
          {current.icon}
          <NameLink
            name={current.label}
            number={current.number}
            title={link.title}
            onOpen={link.onOpen}
          />
          {locked ? null : (
            <button
              ref={anchorRef}
              type="button"
              className="select-input-chevron"
              aria-label={ariaLabel}
              aria-haspopup="listbox"
              aria-expanded={open}
              aria-controls={open ? listId : undefined}
              disabled={disabled}
              onClick={(e) => {
                e.stopPropagation();
                openList();
              }}
            />
          )}
        </div>
        {menu}
      </div>
    );
  }

  return (
    <div
      className={cx(
        'select-input',
        form === 'key' && 'is-key',
        form === 'cap' && 'is-cap',
        open && 'is-open',
        locked && 'is-locked',
      )}
    >
      <button
        ref={anchorRef}
        type="button"
        className={cx(
          form === 'cap' ? 'button-field-key' : 'select-input-trigger',
          form === 'cap' && lit && 'is-on',
          emphasizeEmpty && !value && 'is-empty',
        )}
        aria-label={ariaLabel}
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-controls={open ? listId : undefined}
        aria-readonly={locked || undefined}
        disabled={disabled}
        tabIndex={locked ? -1 : undefined}
        onClick={(e) => {
          e.stopPropagation();
          if (!locked) toggleAt(e.currentTarget);
        }}
        onKeyDown={(e) => {
          if (locked || open || (e.key !== 'ArrowDown' && e.key !== 'ArrowUp')) return;
          e.preventDefault();
          e.stopPropagation();
          toggleAt(e.currentTarget);
        }}
      >
        {steadyWidth ? (
          <span className="select-input-steady">
            {options.map((item) => (
              <span key={item.value || item.label} className="select-input-steady-copy" aria-hidden>
                {item.icon}
                <NameWithSuffix name={item.label} number={item.number} suffix={item.suffix} />
              </span>
            ))}
            <span>
              {current?.icon}
              {current ? (
                <NameWithSuffix
                  className="select-input-label shortens"
                  name={current.label}
                  number={current.number}
                  suffix={current.suffix}
                />
              ) : null}
            </span>
          </span>
        ) : null}
        {steadyWidth ? null : current?.icon}
        {form === 'cap' || steadyWidth ? null : current ? (
          <NameWithSuffix
            className="select-input-label shortens"
            name={current.label}
            number={current.number}
            suffix={current.suffix}
          />
        ) : (
          <span className="select-input-label shortens">{value}</span>
        )}
      </button>
      {menu}
    </div>
  );
}
