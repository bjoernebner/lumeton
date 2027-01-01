import { Button } from '../atoms/Button';
import { FoldChevron, type FoldDirection } from '../atoms/FoldChevron';
import { cx } from '../lib/cx';

/** Folds or opens a dock or a section. */
export function FoldButton({
  direction,
  label,
  className,
  onClick,
}: {
  direction: FoldDirection;
  label: string;
  className?: string;
  onClick: () => void;
}) {
  return (
    <Button className={cx('fold-button', className)} label={label} title={label} onClick={onClick}>
      <FoldChevron direction={direction} />
    </Button>
  );
}
