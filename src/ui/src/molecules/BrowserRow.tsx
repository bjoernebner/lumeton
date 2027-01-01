import { useState, type DragEvent, type PointerEvent, type ReactNode } from 'react';
import { MissingMark } from '../atoms/MissingMark';
import { WarningMark } from '../atoms/WarningMark';
import { NameWithSuffix } from '../atoms/NameWithSuffix';
import { holdsCommandKey } from '../lib/commandKey';
import { cx } from '../lib/cx';
import { ContextMenu, type ContextMenuItem } from './ContextMenu';
import { InlineEdit } from './InlineEdit';

/** Ctrl (or Cmd) toggles, Shift takes a range. */
export interface RowClickKeys {
  readonly toggles: boolean;
  readonly range: boolean;
}

const PLAIN_CLICK: RowClickKeys = { toggles: false, range: false };

/**
 * A row of the Browser. A click selects, a double-click opens the object where it is edited, and the
 * right-click menu starts with the same action, followed by Rename and `menuItems`. Only the name shortens;
 * number and figure always stay.
 */
export function BrowserRow({
  selected,
  isPlace,
  label,
  labelNumber,
  figure,
  checkMark,
  where,
  trailing,
  warning,
  missing,
  title,
  leading,
  onSelect,
  open,
  selectDisabled,
  rightClickSelects = true,
  onMenuOpen,
  onRename,
  renaming,
  onRenameStart,
  onRenameDone,
  draggable,
  onDragStart,
  onCarryStart,
  menuItems = [],
}: {
  selected?: boolean;
  /** The active program or the open effect. */
  isPlace?: boolean;
  label: string;
  /** The sibling number (`siblingNumbers`) or the number of a fixture. */
  labelNumber?: number | null;
  /** At the right end, e.g. a DMX address. */
  figure?: number | string;
  /** The result of the fixture check, which colors the whole row. */
  checkMark?: 'ok' | 'notInOrder';
  /** At the right end, e.g. the folder of a search hit. */
  where?: string;
  /** At the right end, e.g. the colors of the groups that hold a zone. */
  trailing?: ReactNode;
  /** A problem such as a patch collision, as the tooltip of a warning triangle. */
  warning?: string | null;
  /** What an effect needs before it gives light, as a tooltip. */
  missing?: string | null;
  /** Follows the full name and the problem in the tooltip. */
  title?: string;
  /** A type symbol, for an effect also its form. */
  leading?: ReactNode;
  /** With the modifier keys, for a list that selects several rows. */
  onSelect?: (keys: RowClickKeys) => void;
  /** Opens the object where it is edited. Leave it out in the view that is that place. */
  open?: { label: string; onOpen: () => void };
  /** Clicks do not select; the tooltip still works. */
  selectDisabled?: boolean;
  /** Off in a list of choices, where selecting would close the list. */
  rightClickSelects?: boolean;
  /** Lets a list of choices mark the row whose menu is open. */
  onMenuOpen?: () => void;
  onRename?: (name: string) => void;
  /** `uiStore.inlineRenameId` names this row. */
  renaming?: boolean;
  /** The caller opens the field with `startInlineRename`. */
  onRenameStart?: () => void;
  onRenameDone?: () => void;
  /** For example an effect to drop onto a track. */
  draggable?: boolean;
  onDragStart?: (e: DragEvent) => void;
  /** The press that may start a drag by pointer events, in place of `draggable`. */
  onCarryStart?: (e: PointerEvent) => void;
  /** They follow after Rename (see rowMenu). A function is asked only for a right-click. */
  menuItems?: readonly ContextMenuItem[] | (() => readonly ContextMenuItem[]);
}) {
  const [menu, setMenu] = useState<{ x: number; y: number } | null>(null);
  const canSelect = !!onSelect && !selectDisabled;

  const itemsNow = (): readonly ContextMenuItem[] => {
    const own = typeof menuItems === 'function' ? menuItems() : menuItems;
    const editing: readonly ContextMenuItem[] =
      onRename && onRenameStart ? [{ label: 'Rename', onSelect: onRenameStart }, ...own] : own;
    if (!open) return editing;
    // `Open in …` comes first, apart from the entries that edit the row.
    return [
      {
        label: open.label,
        onSelect: open.onOpen,
        disabled: selectDisabled,
        title: selectDisabled ? title : undefined,
      },
      ...editing.map((item, index) => (index === 0 ? { ...item, startsPart: true } : item)),
    ];
  };
  // The name may be cut short in the row.
  const fullName = labelNumber != null ? `${label} ${labelNumber}` : label;
  // What surrounds the name stays while the name field is open.
  const before = leading == null ? null : <span className="browser-row-leading">{leading}</span>;
  const after = (
    <>
      {figure === undefined ? null : <span className="browser-row-figure">{figure}</span>}
      {where === undefined ? null : <span className="browser-row-where shortens">{where}</span>}
      {trailing == null ? null : <span className="browser-row-trailing">{trailing}</span>}
    </>
  );

  return (
    <div
      className={cx(
        'browser-row',
        selected && 'selected',
        isPlace && 'is-place',
        (draggable || onCarryStart) && 'draggable',
        selectDisabled && 'select-disabled',
      )}
      onContextMenu={(e) => {
        if (itemsNow().length === 0) return;
        e.preventDefault();
        e.stopPropagation();
        if (canSelect && rightClickSelects) onSelect?.(PLAIN_CLICK);
        onMenuOpen?.();
        setMenu({ x: e.clientX, y: e.clientY });
      }}
    >
      {renaming && onRename ? (
        <div className={cx('browser-row-main', selected && 'selected')}>
          {before}
          <InlineEdit label={label} onRename={onRename} onDone={() => onRenameDone?.()} />
          {after}
        </div>
      ) : (
        <button
          type="button"
          className={cx(
            'browser-row-main',
            selected && 'selected',
            checkMark === 'ok' && 'is-check-ok',
            checkMark === 'notInOrder' && 'is-check-not-in-order',
          )}
          title={[fullName, warning ?? missing, title].filter(Boolean).join(' · ')}
          disabled={selectDisabled}
          draggable={!!draggable && !selectDisabled}
          onDragStart={
            draggable && !selectDisabled
              ? (e) => {
                  onDragStart?.(e);
                }
              : undefined
          }
          onPointerDown={onCarryStart}
          onClick={(e) => {
            if (canSelect) onSelect?.({ toggles: holdsCommandKey(e), range: e.shiftKey });
          }}
          onDoubleClick={(e) => {
            e.preventDefault();
            if (selectDisabled) return;
            if (open) open.onOpen();
            // With Ctrl or Shift both clicks have picked already, and a plain one would drop the rest.
            else if (canSelect && !holdsCommandKey(e) && !e.shiftKey) onSelect?.(PLAIN_CLICK);
          }}
        >
          {before}
          <NameWithSuffix
            shortens
            className="browser-row-label"
            name={label}
            number={labelNumber}
          />
          {warning ? (
            <span className="browser-row-warning">
              <WarningMark title={warning} />
            </span>
          ) : null}
          {missing ? <MissingMark /> : null}
          {after}
        </button>
      )}
      {menu ? (
        <ContextMenu x={menu.x} y={menu.y} items={itemsNow()} onClose={() => setMenu(null)} />
      ) : null}
    </div>
  );
}
