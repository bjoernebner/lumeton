import { cx } from '../lib/cx';
import { Button } from '../atoms/Button';
import { formatPercent } from '../lib/valueWidgets';

/** Shows the zoom in percent. A click resets it to 100 %. */
export function ZoomResetButton({
  pct,
  className,
  onReset,
}: {
  pct: number;
  className?: string;
  onReset: () => void;
}) {
  return (
    <Button
      className={cx('zoom-reset', className)}
      title="Reset zoom to 100%"
      label={`Zoom ${pct} percent`}
      onClick={onReset}
    >
      {formatPercent(pct)}
    </Button>
  );
}
