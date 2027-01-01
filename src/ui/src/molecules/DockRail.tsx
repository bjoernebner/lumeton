import { Button } from '../atoms/Button';
import { FoldChevron } from '../atoms/FoldChevron';

/** A folded dock: a narrow strip at the edge of the window that opens the dock on a click. */
export function DockRail({
  side,
  name,
  onOpen,
}: {
  side: 'left' | 'right';
  /** For the tooltip (`Open browser`). */
  name: string;
  onOpen: () => void;
}) {
  const label = `Open ${name}`;
  return (
    <Button className={`dock-rail dock-rail-${side}`} label={label} title={label} onClick={onOpen}>
      <FoldChevron direction={side === 'left' ? 'right' : 'left'} />
    </Button>
  );
}
