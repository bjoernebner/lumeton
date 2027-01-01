import { useId, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { CategorySymbol } from '../atoms/CategorySymbol';
import { FoldChevron } from '../atoms/FoldChevron';
import { PinGlyph } from '../atoms/PinGlyph';
import { kindWord } from '../show/catalog/pins';
import { kindWithArticle } from '../show/catalog/wiring';
import {
  searchPalette,
  type SearchGroup,
  type SearchRow,
  type SearchWire,
} from '../show/catalog/palette';
import { cx } from '../lib/cx';
import type { Catalog } from '../protocol/wireTypes';
import { FloatingMenu } from './FloatingMenu';

/** For callers that open the panel to the left of a point. */
export const NODE_SEARCH_W = 300;

export type NodeSearchProps = {
  /** The top left corner on the screen. */
  left: number;
  top: number;
  catalog: Catalog;
  wire: SearchWire | null;
  /**
   * `type` is the node type as files write it, `pin` the pin of the new node for the held wire, if it fits.
   */
  onPick: (type: string, pin?: string) => void;
  /** Goes on without the wire. */
  onDropWire: () => void;
  /** Adds `Tidy Nodes` at the foot. Leave it out where there is nothing to arrange. */
  onTidy?: () => void;
  onClose: () => void;
};

function SectionGlyph({ section }: { section: SearchGroup['section'] }) {
  if (section === 'matches') return null;
  return <CategorySymbol category={section} />;
}

/**
 * The search for a new node. With a wire in hand it lists the nodes that fit it first and names the pin.
 * Enter adds the selected row, Escape closes and drops the wire. It also opens on a right-click on the empty
 * canvas, so `Tidy Nodes` is here too, outside of the search and its keys.
 */
export function NodeSearch({
  left,
  top,
  catalog,
  wire,
  onPick,
  onDropWire,
  onTidy,
  onClose,
}: NodeSearchProps) {
  const [query, setQuery] = useState('');
  const [othersOpen, setOthersOpen] = useState(false);
  const [activeId, setActiveId] = useState<string | null>(null);
  const inputRef = useRef<HTMLInputElement>(null);
  const listRef = useRef<HTMLDivElement>(null);
  const listId = useId();

  const result = useMemo(() => searchPalette(catalog, query, wire), [catalog, query, wire]);
  const fittingRows = result.groups.flatMap((group) => group.rows);
  const visibleRows = othersOpen ? [...fittingRows, ...result.others] : fittingRows;
  const active = visibleRows.find((row) => row.type === activeId) ?? visibleRows[0];

  useLayoutEffect(() => {
    inputRef.current?.focus();
  }, []);

  useLayoutEffect(() => {
    if (!active) return;
    listRef.current
      ?.querySelector(`[data-row-id="${CSS.escape(active.type)}"]`)
      ?.scrollIntoView({ block: 'nearest' });
  }, [active]);

  const pick = (row: SearchRow) => onPick(row.type, row.pin?.name);

  const step = (by: number) => {
    if (visibleRows.length === 0) return;
    const index = active ? visibleRows.indexOf(active) : -1;
    const next = visibleRows[(index + by + visibleRows.length) % visibleRows.length];
    if (next) setActiveId(next.type);
  };

  const rowButton = (row: SearchRow, fits: boolean) => (
    <button
      key={row.type}
      type="button"
      role="option"
      aria-selected={row === active}
      data-row-id={row.type}
      className={cx('node-search-row', row === active && 'active', !fits && 'other')}
      title={row.description}
      onPointerMove={() => setActiveId(row.type)}
      onClick={() => pick(row)}
    >
      <span className="shortens">{row.label}</span>
      {row.pin && wire ? (
        <span className="node-search-pin">
          {wire.direction === 'takes' ? `into ${row.pin.label}` : `from ${row.pin.label}`}
        </span>
      ) : null}
    </button>
  );

  const verb = wire?.direction === 'gives' ? 'give' : 'take';

  return (
    <FloatingMenu
      x={left}
      y={top}
      className="node-search"
      role="dialog"
      ariaLabel="Add node"
      onClose={onClose}
      portal={false}
      style={{ width: NODE_SEARCH_W }}
    >
      <label className="node-search-query">
        <input
          ref={inputRef}
          type="search"
          className="node-search-input"
          value={query}
          placeholder="add node"
          aria-label="Add node"
          aria-controls={listId}
          onChange={(e) => {
            setQuery(e.target.value);
            setActiveId(null);
          }}
          onKeyDown={(e) => {
            if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
              e.preventDefault();
              step(e.key === 'ArrowDown' ? 1 : -1);
            } else if (e.key === 'Enter') {
              e.preventDefault();
              if (active) pick(active);
            } else if (e.key === 'Tab') {
              // Tab moves through the rows like the arrow keys.
              e.preventDefault();
              step(e.shiftKey ? -1 : 1);
            }
          }}
        />
        {wire ? (
          <button
            type="button"
            className="node-search-chip"
            title="Search without the wire"
            onClick={() => {
              onDropWire();
              inputRef.current?.focus();
            }}
          >
            {wire.direction}
            <PinGlyph kind={wire.kind} />
            {kindWord(wire.kind)}
            <span aria-hidden>×</span>
          </button>
        ) : null}
      </label>
      <div className="node-search-list" role="listbox" id={listId} ref={listRef}>
        {result.groups.map((group) => (
          <div key={group.section} role="group" aria-label={group.label || 'Matches'}>
            {group.label ? (
              <div className="node-search-group">
                <SectionGlyph section={group.section} />
                {group.label}
              </div>
            ) : null}
            {group.rows.map((row) => rowButton(row, true))}
          </div>
        ))}
        {fittingRows.length === 0 && result.others.length === 0 ? (
          <p className="node-search-none">No node is called that.</p>
        ) : null}
        {wire && result.others.length > 0 ? (
          <div role="group" aria-label="Others">
            <button
              type="button"
              className="node-search-others"
              aria-expanded={othersOpen}
              onClick={() => {
                setOthersOpen((open) => !open);
                inputRef.current?.focus();
              }}
            >
              <FoldChevron direction={othersOpen ? 'down' : 'right'} />
              {result.others.length} more {result.others.length === 1 ? 'does' : 'do'} not {verb}{' '}
              {kindWithArticle(wire.kind)}
            </button>
            {othersOpen ? result.others.map((row) => rowButton(row, false)) : null}
          </div>
        ) : null}
      </div>
      {onTidy ? (
        <button
          type="button"
          className="node-search-tidy"
          title="Lay the nodes out from left to right along their wires"
          onClick={onTidy}
        >
          Tidy Nodes
        </button>
      ) : null}
    </FloatingMenu>
  );
}
