import { useRef, useState, type ReactNode } from 'react';
import { Button } from '../atoms/Button';
import { MenuItem } from '../atoms/MenuItem';
import { MenuRule } from '../atoms/MenuRule';
import { FloatingMenu } from './FloatingMenu';

interface FilterEntry {
  value: string;
  label: string;
  glyph: ReactNode;
  checked: boolean;
  /** Together with the ticks of the other sorts it would leave nothing. */
  unavailable: boolean;
}

/** The entries of one sort, e.g. kinds or forms. */
export interface FilterSort {
  /** Only for screen readers. */
  label: string;
  entries: readonly FilterEntry[];
  onToggle: (value: string) => void;
}

/**
 * The filter beside a search field. It opens a list to tick, which stays open. A sort without a tick lets
 * everything through. `Clear` is always there, so nothing moves.
 */
export function FilterButton({
  sorts,
  ariaLabel,
  onClear,
}: {
  sorts: readonly FilterSort[];
  ariaLabel: string;
  onClear: () => void;
}) {
  const anchor = useRef<HTMLSpanElement>(null);
  const [menu, setMenu] = useState<{ x: number; y: number } | null>(null);
  const filtering = sorts.some((sort) => sort.entries.some((entry) => entry.checked));
  return (
    <span className="filter-button" ref={anchor}>
      <Button
        look="tiny"
        title={ariaLabel}
        pressed={filtering}
        expanded={menu !== null}
        onClick={() => {
          if (menu) {
            setMenu(null);
            return;
          }
          const box = anchor.current?.getBoundingClientRect();
          if (box) setMenu({ x: box.left, y: box.bottom + 2 });
        }}
      >
        <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden>
          <path
            d="M1.5 2h9L7 6.5v3.5L5 9V6.5z"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.3"
            strokeLinejoin="round"
          />
        </svg>
      </Button>
      {menu ? (
        <FloatingMenu
          x={menu.x}
          y={menu.y}
          className="context-menu filter-menu"
          ariaLabel={ariaLabel}
          ignoreRefs={[anchor]}
          onClose={() => setMenu(null)}
        >
          <MenuItem disabled={!filtering} onSelect={onClear}>
            Clear
          </MenuItem>
          <MenuRule />
          {sorts.map((sort) => (
            <div key={sort.label} className="filter-menu-sort" role="group" aria-label={sort.label}>
              {sort.entries.map((entry) => (
                <MenuItem
                  key={entry.value}
                  role="menuitemcheckbox"
                  checked={entry.checked}
                  disabled={entry.unavailable && !entry.checked}
                  onSelect={() => sort.onToggle(entry.value)}
                >
                  <span className="context-menu-entry">
                    {entry.glyph}
                    {entry.label}
                    <span className="filter-menu-check">{entry.checked ? '✓' : ''}</span>
                  </span>
                </MenuItem>
              ))}
            </div>
          ))}
        </FloatingMenu>
      ) : null}
    </span>
  );
}
