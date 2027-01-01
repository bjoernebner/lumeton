import { useState, type CSSProperties, type ReactNode } from 'react';
import { Button } from '../atoms/Button';
import { FoldChevron } from '../atoms/FoldChevron';
import { NameWithSuffix } from '../atoms/NameWithSuffix';
import { WarningMark } from '../atoms/WarningMark';
import { cx } from '../lib/cx';
import { ContextMenu, type ContextMenuItem } from './ContextMenu';
import { InlineEdit } from './InlineEdit';

/** `width` is a grid track, e.g. `284px`. */
export interface LibraryTableColumn {
  readonly heading: string;
  readonly width: string;
}

/**
 * A table of library entries. The last column holds the key of the selected row. Without headings it starts
 * with its rows.
 */
export function LibraryTable({
  columns,
  showHeadings = true,
  label,
  children,
}: {
  columns: readonly LibraryTableColumn[];
  showHeadings?: boolean;
  label: string;
  children: ReactNode;
}) {
  const style = {
    '--library-table-columns': `${columns.map((column) => column.width).join(' ')} auto`,
  } as CSSProperties;
  return (
    <div className="library-table" role="table" aria-label={label} style={style}>
      {showHeadings ? (
        <div className="library-table-head" role="row">
          {columns.map((column) => (
            <span key={column.heading} role="columnheader">
              {column.heading}
            </span>
          ))}
        </div>
      ) : null}
      {children}
    </div>
  );
}

/** The word above a group of rows, e.g. `dim`. */
export function LibraryTableGroup({ label }: { label: string }) {
  return <div className="library-table-group">{label}</div>;
}

/** Shown while the list is empty (`No stages yet`). */
export function LibraryTablePlaceholder({ children }: { children: string }) {
  return <div className="library-table-placeholder">{children}</div>;
}

/** A row that opens to others, e.g. a manufacturer or a device. */
export function LibraryTableBranch({
  name,
  depth = 0,
  open,
  cell,
  onToggle,
}: {
  name: string;
  /** The level of indentation. */
  depth?: number;
  open: boolean;
  /** The manufacturer of a device found by the search. */
  cell?: string;
  onToggle: () => void;
}) {
  return (
    <div
      className="library-table-row library-table-branch"
      role="row"
      aria-expanded={open}
      onClick={onToggle}
    >
      <span className="library-table-name" role="cell" title={name} style={indentOf(depth)}>
        <FoldChevron direction={open ? 'down' : 'right'} />
        <span className="shortens">{name}</span>
      </span>
      {cell === undefined ? null : (
        <span className="shortens" role="cell" title={cell}>
          {cell}
        </span>
      )}
    </div>
  );
}

function indentOf(depth: number): CSSProperties | undefined {
  return depth > 0 ? ({ '--library-table-depth': depth } as CSSProperties) : undefined;
}

/** The key of the selected row, e.g. `Open in Effect`. */
export interface LibraryRowKey {
  readonly label: string;
  readonly onClick: () => void;
  readonly disabled?: boolean;
  /** On a disabled key the reason. */
  readonly title?: string;
}

/**
 * An entry of a library table. A click selects it, a double-click does what its key does, and `warning` marks
 * a broken file.
 */
export function LibraryTableRow({
  name,
  nameNumber,
  depth = 0,
  cells = [],
  warning,
  picked,
  onPick,
  rowKey,
  menuItems,
  renaming = false,
  onRename,
  onRenameDone,
}: {
  name: string;
  nameNumber?: number;
  /** The level of indentation below a `LibraryTableBranch`. */
  depth?: number;
  /** `title` is the tooltip for a cell that is cut short. */
  cells?: readonly { readonly content: ReactNode; readonly title: string }[];
  warning?: string;
  picked: boolean;
  onPick: () => void;
  rowKey?: LibraryRowKey;
  menuItems: readonly ContextMenuItem[];
  /** `uiStore.inlineRenameId` names this row. */
  renaming?: boolean;
  onRename?: (name: string) => void;
  onRenameDone?: () => void;
}) {
  const [menu, setMenu] = useState<{ x: number; y: number } | null>(null);
  const fullName = nameNumber === undefined ? name : `${name} ${nameNumber}`;
  return (
    <div
      className={cx('library-table-row', picked && 'is-picked')}
      role="row"
      aria-selected={picked}
      onClick={onPick}
      onDoubleClick={(e) => {
        // A double-click on the key itself has clicked it already.
        if (e.target instanceof Element && e.target.closest('button')) return;
        if (!renaming && rowKey && !rowKey.disabled) rowKey.onClick();
      }}
      onContextMenu={(e) => {
        e.preventDefault();
        onPick();
        if (menuItems.length > 0) setMenu({ x: e.clientX, y: e.clientY });
      }}
    >
      <span
        className="library-table-name"
        role="cell"
        title={warning ?? fullName}
        style={indentOf(depth)}
      >
        {renaming && onRename ? (
          <InlineEdit label={name} onRename={onRename} onDone={() => onRenameDone?.()} />
        ) : (
          <>
            <NameWithSuffix className="shortens" name={name} number={nameNumber} />
            {warning ? <WarningMark title={warning} /> : null}
          </>
        )}
      </span>
      {cells.map((cell, index) => (
        <span key={index} className="shortens" role="cell" title={cell.title}>
          {cell.content}
        </span>
      ))}
      {/* A disabled button gets no pointer events, so the cell carries the tooltip. */}
      <span
        className="library-table-key"
        role="cell"
        title={picked && rowKey?.disabled ? rowKey.title : undefined}
      >
        {picked && rowKey ? (
          <Button
            look="text"
            disabled={rowKey.disabled}
            title={rowKey.title}
            onClick={rowKey.onClick}
          >
            {rowKey.label}
          </Button>
        ) : null}
      </span>
      {menu ? (
        <ContextMenu x={menu.x} y={menu.y} items={menuItems} onClose={() => setMenu(null)} />
      ) : null}
    </div>
  );
}
