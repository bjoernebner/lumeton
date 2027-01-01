import { cx } from '../lib/cx';

/**
 * A name, the number that tells it from siblings of the same name (`siblingNumbers`) or that of a fixture,
 * and a suffix after ` · `, e.g. `Color · hue`. If space is short, the suffix shortens first, then the name,
 * never the number.
 */
export function NameWithSuffix({
  name,
  number,
  suffix,
  shortens = false,
  className,
}: {
  name: string;
  number?: number | null;
  suffix?: number | string | null;
  /** Ends in `…` where its place is too narrow, also without a number or a suffix. */
  shortens?: boolean;
  className?: string;
}) {
  const hasSuffix = suffix != null && suffix !== '';
  return (
    <span className={cx((shortens || hasSuffix || number != null) && 'name-shortens', className)}>
      <span className="name-text">{name}</span>
      {number != null ? <span className="name-number"> {number}</span> : null}
      {hasSuffix ? <span className="name-suffix"> · {suffix}</span> : null}
    </span>
  );
}
