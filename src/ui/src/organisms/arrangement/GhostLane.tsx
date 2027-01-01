import { useState } from 'react';
import { BeatGrid } from '../../atoms/BeatGrid';
import { clipContentFromDrag, isClipContentDrag } from '../../lib/clipContentDrag';
import { cx } from '../../lib/cx';
import { CLIP_GAP, ROW_H } from '../../lib/rowGeometry';
import type { TempoMap } from '../../show/tempoMap';
import { commands } from '../../state/commands';
import { useNewGroupMenu, useNoRoomForGroup } from '../track/useNewGroup';
import { dropStretchAt, type DropStretch } from './contentDrop';
import { DropGhost } from './DropGhost';
import { beatAtPointer } from './pointerBeat';

/**
 * The lane of the ghost track. A click opens the menu for a new group, a dropped effect makes a new group
 * with a clip. Does nothing when the show has its maximum of groups.
 */
export function GhostLane({
  width,
  beatPx,
  map,
}: {
  width: number;
  beatPx: number;
  map: TempoMap;
}) {
  const [stretch, setStretch] = useState<DropStretch | null>(null);
  const menu = useNewGroupMenu();
  const noRoom = useNoRoomForGroup();
  return (
    <div
      className={cx('arrangement-ghost-lane', stretch && 'is-drop-target', noRoom && 'is-full')}
      style={{ height: ROW_H }}
      title={noRoom ?? undefined}
      onClick={(e) => {
        // React bubbles clicks out of the portaled menu.
        if (noRoom !== null || !e.currentTarget.contains(e.target as Node)) return;
        menu.open(e.clientX, e.clientY);
      }}
      onDragOver={(e) => {
        if (noRoom !== null || !isClipContentDrag(e)) return;
        const next = dropStretchAt([], map, beatAtPointer(e, beatPx));
        if (!next) return;
        e.preventDefault();
        e.dataTransfer.dropEffect = 'copy';
        if (next.start !== stretch?.start || next.length !== stretch.length) setStretch(next);
      }}
      onDragLeave={(e) => {
        if (!e.currentTarget.contains(e.relatedTarget as Node)) setStretch(null);
      }}
      onDrop={(e) => {
        setStretch(null);
        const content = clipContentFromDrag(e);
        const dropped = dropStretchAt([], map, beatAtPointer(e, beatPx));
        if (noRoom !== null || !content || !dropped) return;
        e.preventDefault();
        commands.addGroupWithClip(content, { start: dropped.start }, dropped.length);
      }}
    >
      <BeatGrid width={width} beatPx={beatPx} map={map} />
      {stretch ? <DropGhost stretch={stretch} beatPx={beatPx} height={ROW_H - CLIP_GAP} /> : null}
      {menu.element}
    </div>
  );
}
