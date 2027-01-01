import { cx } from '../lib/cx';

export type PaletteCell<Id extends string> = { id: Id; color: string; name: string };

/** A grid of color cells. `menuitemradio` inside a menu, `option` inside a listbox. */
export function PaletteGrid<Id extends string>({
  cells,
  value,
  role,
  onPick,
}: {
  cells: readonly PaletteCell<Id>[];
  value: Id;
  role: 'menuitemradio' | 'option';
  onPick: (id: Id) => void;
}) {
  return (
    <div className="palette-grid">
      {cells.map((cell) => {
        const selected = cell.id === value;
        return (
          <button
            key={cell.id}
            type="button"
            role={role}
            aria-checked={role === 'menuitemradio' ? selected : undefined}
            aria-selected={role === 'option' ? selected : undefined}
            className={cx('palette-grid-cell', selected && 'selected')}
            style={{ background: cell.color }}
            title={cell.name}
            aria-label={cell.name}
            onClick={() => onPick(cell.id)}
          />
        );
      })}
    </div>
  );
}
