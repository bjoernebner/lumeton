import type { MouseEvent, ReactNode } from 'react';
import { cx } from '../lib/cx';

/**
 * The title of a workspace bar: kind, symbol and name (`effect ◐ Color Chase`). A double-click on the name
 * asks for `nameField`, which replaces it while open. `nameLink` turns the name into a link.
 */
export function WorkspaceBarTitle({
  kind,
  symbol,
  name,
  number,
  nameField,
  nameLink,
  after,
  onNameDoubleClick,
  onContextMenu,
}: {
  kind?: string;
  symbol?: ReactNode;
  name?: string;
  /** Tells the thing from siblings of the same name. */
  number?: number | undefined;
  /** Shown instead of the name. */
  nameField?: ReactNode;
  /** `title` reads `Open <Name> in <place>`. */
  nameLink?: { title: string; onOpen: () => void };
  /** Follows the name in the same size. */
  after?: ReactNode;
  onNameDoubleClick?: () => void;
  onContextMenu?: (e: MouseEvent) => void;
}) {
  return (
    <span className="workspace-bar-title" onContextMenu={onContextMenu}>
      {kind ? <span className="workspace-bar-kind">{kind}</span> : null}
      {symbol ? <span className="workspace-bar-symbol">{symbol}</span> : null}
      {nameField ? (
        <span className="workspace-bar-name-field">{nameField}</span>
      ) : name ? (
        <span
          className={cx('workspace-bar-name shortens', nameLink && 'is-link')}
          title={number == null ? name : `${name} ${number}`}
          onDoubleClick={onNameDoubleClick}
        >
          {nameLink ? (
            <button
              type="button"
              className="name-link"
              title={nameLink.title}
              onClick={nameLink.onOpen}
            >
              <span>
                {name}
                {number == null ? null : <span className="name-number"> {number}</span>}
              </span>
            </button>
          ) : (
            <>
              {name}
              {number == null ? null : <span className="name-number"> {number}</span>}
            </>
          )}
        </span>
      ) : null}
      {after ? <span className="workspace-bar-after">{after}</span> : null}
    </span>
  );
}
