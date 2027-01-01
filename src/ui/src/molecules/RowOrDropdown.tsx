import { useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import { observeSize } from '../hooks/observeSize';
import { cx } from '../lib/cx';

/**
 * Choices as a row, or as a dropdown if not all of them fit. A hidden copy of the row measures its width,
 * before the first paint and on every resize. `align` is for the row.
 */
export function RowOrDropdown({
  renderRow,
  dropdown,
  align = 'start',
  className,
}: {
  /** `copy` is true for the hidden copy, which leaves out name fields. */
  renderRow: (copy: boolean) => ReactNode;
  dropdown: ReactNode;
  align?: 'start' | 'end';
  className?: string;
}) {
  const roomRef = useRef<HTMLDivElement>(null);
  const copyRef = useRef<HTMLDivElement>(null);
  const [fits, setFits] = useState(true);
  useLayoutEffect(() => {
    const room = roomRef.current;
    const copy = copyRef.current;
    if (!room || !copy) return;
    const sync = () =>
      setFits(copy.getBoundingClientRect().width <= room.getBoundingClientRect().width);
    sync();
    return observeSize([room, copy], sync);
  }, []);
  return (
    <div ref={roomRef} className={cx('row-or-dropdown', align === 'end' && 'is-end', className)}>
      <div ref={copyRef} className="row-or-dropdown-copy" aria-hidden inert>
        {renderRow(true)}
      </div>
      {fits ? renderRow(false) : dropdown}
    </div>
  );
}
