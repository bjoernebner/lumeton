import { cx } from '../lib/cx';
import type { Form } from '../protocol/wireTypes';

/** The offsets of the three cells of 3 px, 1 px apart. */
const CELL_AT = [0, 4, 8] as const;

/** Whether the cell in column `x` and row `y` (0 to 2) is lit. */
const LIT: Record<Form, (x: number, y: number) => boolean> = {
  point: (x, y) => x === 1 && y === 1,
  line: (_x, y) => y === 1,
  area: () => true,
};

/**
 * The form of an effect as a 3 x 3 grid of cells. Square, because circles stand for lamps, knobs and pins.
 */
export function FormIcon({ form, className }: { form: Form; className?: string }) {
  return (
    <svg
      className={cx('form-icon', className)}
      viewBox="0 0 11 11"
      width="11"
      height="11"
      role="img"
      aria-label={form}
    >
      <title>{form}</title>
      {CELL_AT.flatMap((top, y) =>
        CELL_AT.map((left, x) => (
          <rect
            key={`${x}:${y}`}
            className={LIT[form](x, y) ? 'form-icon-lit' : 'form-icon-off'}
            x={left}
            y={top}
            width="3"
            height="3"
          />
        )),
      )}
    </svg>
  );
}
