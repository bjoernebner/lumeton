import type { CSSProperties, DragEvent, ReactNode } from 'react';
import { FoldChevron } from '../atoms/FoldChevron';
import { cx } from '../lib/cx';
import { DisclosureButton } from './DisclosureButton';

/** From `useDropTarget`. */
interface DropHandlers {
  onDragEnter: (e: DragEvent) => void;
  onDragOver: (e: DragEvent) => void;
  onDragLeave: (e: DragEvent) => void;
  onDrop: (e: DragEvent) => void;
}

/**
 * An item of the Browser tree: the arrow (with `onToggle`), the row and the nested children. A long list that
 * only renders the visible rows is flat and uses `depth` instead.
 */
export function TreeNode({
  row,
  depth = 0,
  expanded = false,
  onToggle,
  toggleLabel,
  children,
  className,
  dropTarget,
  onRowPointerEnter,
}: {
  row: ReactNode;
  depth?: number;
  expanded?: boolean;
  onToggle?: () => void;
  /** For screen readers, e.g. "structure" for "Unfold structure". */
  toggleLabel?: string;
  children?: ReactNode;
  className?: string;
  /** For a folder of the user library. */
  dropTarget?: DropHandlers;
  /** The row itself, without its children. */
  onRowPointerEnter?: () => void;
}) {
  return (
    <li
      className={cx('tree-node', className)}
      style={depth > 0 ? ({ '--tree-depth': depth } as CSSProperties) : undefined}
      {...dropTarget}
    >
      <div className="tree-node-row" onPointerEnter={onRowPointerEnter}>
        {onToggle ? (
          <DisclosureButton
            className="tree-node-expand"
            expanded={expanded}
            title={`${expanded ? 'Fold' : 'Unfold'} ${toggleLabel ?? 'children'}`}
            onToggle={onToggle}
          >
            <FoldChevron direction={expanded ? 'down' : 'right'} />
          </DisclosureButton>
        ) : (
          <span className="tree-node-expand" aria-hidden />
        )}
        {row}
      </div>
      {expanded ? children : null}
    </li>
  );
}
