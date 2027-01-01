import type { ReactNode } from 'react';
import { Button } from '../../atoms/Button';
import { Tooltip } from '../../atoms/Tooltip';
import { useHoverTooltip } from '../../hooks/useHoverTooltip';
import { cx } from '../../lib/cx';

/**
 * A small key that may be disabled with a reason. A disabled button gets no pointer events, so the frame
 * carries the tooltip.
 */
export function LimitedKey({
  title,
  limit,
  className,
  onClick,
  children,
}: {
  title: string;
  /** The reason, or null while the key works. */
  limit: string | null;
  className?: string;
  onClick: () => void;
  children: ReactNode;
}) {
  const tooltip = useHoverTooltip(limit !== null);
  return (
    <span className={cx('limited-key', className)} {...tooltip.handlers}>
      <Button
        look="tiny"
        title={limit ? undefined : title}
        label={title}
        disabled={limit !== null}
        onClick={onClick}
      >
        {children}
      </Button>
      {tooltip.anchor && limit ? <Tooltip anchor={tooltip.anchor} text={limit} /> : null}
    </span>
  );
}
