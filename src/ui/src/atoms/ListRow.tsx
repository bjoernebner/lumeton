import type { CSSProperties, ReactNode } from 'react';
import { cx } from '../lib/cx';

/** A row of the Inspector lists. With a click handler the whole row is a button. */
export function ListRow({
  name,
  detail,
  value,
  accent,
  editor,
  title,
  selected = false,
  onClick,
  onDoubleClick,
}: {
  name: ReactNode;
  detail?: ReactNode;
  /** On the right, e.g. a count. */
  value?: ReactNode;
  /** A CSS color, e.g. that of a track. */
  accent?: string;
  /** Replaces the content while the row is renamed. */
  editor?: ReactNode;
  title?: string;
  /** Its fields are open beside the list. */
  selected?: boolean;
  onClick?: () => void;
  onDoubleClick?: () => void;
}) {
  const body = (
    <>
      <span className="list-row-name shortens">{name}</span>
      {detail != null ? <span className="list-row-detail">{detail}</span> : null}
      {value != null ? <span className="list-row-value">{value}</span> : null}
    </>
  );
  const style = accent ? ({ '--list-row-accent': accent } as CSSProperties) : undefined;
  return (
    <li
      className={cx(
        'list-row',
        accent && 'has-accent',
        selected && 'is-selected',
        !editor && (onClick || onDoubleClick) && 'is-link',
      )}
      style={style}
    >
      {editor ??
        (onClick || onDoubleClick ? (
          <button
            type="button"
            className="list-row-main"
            title={title}
            onClick={onClick}
            onDoubleClick={onDoubleClick}
          >
            {body}
          </button>
        ) : (
          <div className="list-row-main" title={title}>
            {body}
          </div>
        ))}
    </li>
  );
}
