import type { ReactNode } from 'react';
import { cx } from '../lib/cx';
import { FoldButton } from './FoldButton';

/** The key that folds the dock. */
interface BarDockFold {
  side: 'left' | 'right';
  /** For the tooltip (`Fold browser`). */
  label: string;
  onFold: () => void;
}

/**
 * The bar above docks, sections, graph, stage and field: a title on the left, a mode switch or keys on the
 * right.
 */
export function WorkspaceBar({
  children,
  end,
  dock,
  className,
}: {
  children: ReactNode;
  end?: ReactNode;
  dock?: BarDockFold;
  className?: string;
}) {
  const dockKey = dock ? (
    <FoldButton
      direction={dock.side}
      label={`Fold ${dock.label}`}
      className="workspace-bar-dock"
      onClick={dock.onFold}
    />
  ) : null;
  return (
    <div className={cx('workspace-bar', className)}>
      {dock?.side === 'left' ? dockKey : null}
      <span className="workspace-bar-start">{children}</span>
      {end ? <span className="workspace-bar-end">{end}</span> : null}
      {dock?.side === 'right' ? dockKey : null}
    </div>
  );
}
