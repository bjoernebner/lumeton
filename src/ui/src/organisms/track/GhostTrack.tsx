import { useRef, type CSSProperties, type DragEvent } from 'react';
import { Button } from '../../atoms/Button';
import { useDropTarget } from '../../hooks/useDropTarget';
import { clipContentFromDrag, isClipContentDrag } from '../../lib/clipContentDrag';
import { cx } from '../../lib/cx';
import type { NewClipContent } from '../../protocol/wireTypes';
import { useNewGroupMenu, useNoRoomForGroup } from './useNewGroup';

/**
 * The place after the last track, which adds a group. A click opens the menu of group types; with
 * `onContentDrop` a dropped effect makes a group with a clip. Disabled when the show has its maximum of
 * groups.
 */
export function GhostTrack({
  className,
  style,
  onContentDrop,
}: {
  className: string;
  style?: CSSProperties;
  onContentDrop?: (content: NewClipContent, e: DragEvent) => void;
}) {
  const anchor = useRef<HTMLDivElement>(null);
  const menu = useNewGroupMenu();
  const noRoom = useNoRoomForGroup();
  const drop = useDropTarget(
    (e) => noRoom === null && onContentDrop !== undefined && isClipContentDrag(e),
    (e) => {
      const content = clipContentFromDrag(e);
      if (content) onContentDrop?.(content, e);
    },
  );
  return (
    <div
      ref={anchor}
      className={cx(className, drop.over && 'is-drop-target', noRoom && 'is-full')}
      style={style}
      title={noRoom ?? undefined}
      {...drop.handlers}
    >
      <Button
        className="ghost-track"
        disabled={noRoom !== null}
        onClick={() => {
          const box = anchor.current?.getBoundingClientRect();
          if (box) menu.open(box.left, box.top + Math.min(box.height, 32));
        }}
      >
        <span className="ghost-track-label">+ group</span>
      </Button>
      {menu.element}
    </div>
  );
}
