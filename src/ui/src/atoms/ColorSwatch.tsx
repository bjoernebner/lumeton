import { cx } from '../lib/cx';

/** `className` only places it. */
export function ColorSwatch({ color, className }: { color?: string; className?: string }) {
  return (
    <span className={cx('color-swatch', className)} style={{ background: color }} aria-hidden />
  );
}
