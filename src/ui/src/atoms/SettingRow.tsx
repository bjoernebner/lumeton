import type { ReactNode } from 'react';
import { cx } from '../lib/cx';

/**
 * A row of settings in Inspector and Settings: label, control and value column. Without `value` the control
 * uses both columns. `fieldKey` joins a key to the right end of the field. `inactive` dims the label of a
 * value without effect. `stacked` puts the control under the label.
 */
export function SettingRow({
  label,
  glyph,
  title,
  inactive = false,
  stacked = false,
  children,
  value,
  fieldKey,
  className,
}: {
  label: ReactNode;
  /** Before the label, e.g. for the kind of an input. */
  glyph?: ReactNode;
  title?: string;
  inactive?: boolean;
  stacked?: boolean;
  children?: ReactNode;
  /** Leave it out to give the control both columns. */
  value?: ReactNode;
  /** A key joined to the right end of the field. */
  fieldKey?: ReactNode;
  className?: string;
}) {
  const wide = value === undefined || stacked;
  // A value alone may grow left over the empty control column.
  const alone = !wide && (children === undefined || children === null || children === false);
  const joined = (field: ReactNode) =>
    fieldKey === undefined || fieldKey === null ? (
      field
    ) : (
      <div className="setting-joined">
        <div className="setting-joined-field">{field}</div>
        {fieldKey}
      </div>
    );
  return (
    <div
      className={cx('setting-row', inactive && 'is-inactive', stacked && 'is-stacked', className)}
      title={title}
    >
      <span className="setting-row-label">
        {glyph}
        {label}
      </span>
      <div className={cx('setting-row-control', wide && 'is-wide')}>
        {wide ? joined(children) : children}
      </div>
      {wide ? null : (
        <div className={cx('setting-row-value', alone && 'is-alone')}>{joined(value)}</div>
      )}
    </div>
  );
}
