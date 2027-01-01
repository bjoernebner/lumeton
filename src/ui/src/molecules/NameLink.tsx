import { NameWithSuffix } from '../atoms/NameWithSuffix';
import { cx } from '../lib/cx';

/**
 * A name that opens its object where it is edited. The hover fill reaches past the text on both sides, so the
 * text does not move. `.name-link` is also used in choice fields and in the bar of the Inspector.
 */
export function NameLink({
  name,
  number,
  title,
  onOpen,
  className,
}: {
  name: string;
  /** Tells the name from siblings of the same name. */
  number?: number | undefined;
  /** `Open <Name> in <place>` */
  title: string;
  onOpen: () => void;
  className?: string;
}) {
  return (
    <button
      type="button"
      className={cx('name-link', className)}
      title={title}
      onClick={(e) => {
        e.stopPropagation();
        onOpen();
      }}
    >
      <NameWithSuffix name={name} number={number} />
    </button>
  );
}
