import { useState, type ReactNode } from 'react';
import { Button } from '../atoms/Button';
import { Tooltip } from '../atoms/Tooltip';
import { useHoverTooltip } from '../hooks/useHoverTooltip';
import { cx } from '../lib/cx';

/**
 * A value in the time display of the transport. A click opens `editor` in its place, which calls `close` when
 * it is done. Without `editor` the value is read-only, e.g. the tempo of the MIDI clock, and `title` says
 * where it comes from.
 */
export function ReadoutField({
  value,
  unit,
  title,
  className,
  editor,
}: {
  value: string;
  unit?: string;
  title: string;
  /** Sets the fixed width, also of the open editor. */
  className?: string;
  editor?: (close: () => void) => ReactNode;
}) {
  const [editing, setEditing] = useState(false);
  const tooltip = useHoverTooltip(editor === undefined);
  if (editor === undefined) {
    return (
      <span
        className={cx('readout-field', 'is-read-only', className)}
        aria-label={unit ? `${title}: ${value} ${unit}` : `${title}: ${value}`}
        {...tooltip.handlers}
      >
        <output className="readout-field-value">{value}</output>
        {unit ? <small className="readout-field-unit">{unit}</small> : null}
        {tooltip.anchor && <Tooltip anchor={tooltip.anchor} text={title} />}
      </span>
    );
  }
  if (editing) {
    return (
      <span className={cx('readout-field', 'is-editing', className)}>
        {editor(() => setEditing(false))}
      </span>
    );
  }
  return (
    <Button
      className={cx('readout-field', className)}
      title={title}
      label={unit ? `${title}: ${value} ${unit}` : `${title}: ${value}`}
      onClick={() => setEditing(true)}
    >
      <output className="readout-field-value">{value}</output>
      {unit ? <small className="readout-field-unit">{unit}</small> : null}
    </Button>
  );
}
