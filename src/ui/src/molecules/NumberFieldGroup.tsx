import type { ReactNode } from 'react';
import { cx } from '../lib/cx';

/**
 * Numbers that belong together in one field, e.g. `x y z`. Each part is a `NumberField` with the form `part`
 * and its own name. Units are hidden where the row is too narrow. `found` marks values from the check.
 */
export function NumberFieldGroup({
  ariaLabel,
  found = false,
  fromTo = false,
  children,
}: {
  ariaLabel: string;
  /** The values come from the check and are not applied yet. */
  found?: boolean;
  /** For `from` and `to`, so both numbers get the same room. */
  fromTo?: boolean;
  children: ReactNode;
}) {
  return (
    <div
      className={cx('number-field-group', found && 'is-found', fromTo && 'is-from-to')}
      role="group"
      aria-label={ariaLabel}
    >
      {children}
    </div>
  );
}

/** A read-only part, e.g. `to` of a patch address, which follows from the fixture type. */
export function NumberFieldPartText({
  partName,
  title,
  children,
}: {
  partName: string;
  title?: string;
  children: ReactNode;
}) {
  return (
    <span className="number-field number-field--part is-read-only" title={title}>
      <span className="number-field-part-name">{partName}</span>
      <span className="shortens">{children}</span>
    </span>
  );
}
