import { useState, type DragEvent, type MouseEvent as ReactMouseEvent } from 'react';
import { create } from 'zustand';
import { SCENE_TRACK_MIME, TRACK_MIME } from '../../lib/dragTypes';
import type { Group, Show, Track } from '../../protocol/wireTypes';
import { isSceneGroup } from '../../show/groupTypes';
import { groupOfTrack } from '../../show/showLookup';
import { commands } from '../../state/commands';
import { engineState } from '../../state/commands/context';
import { useUiStore } from '../../state/uiStore';

function isTrackDrag(e: DragEvent): boolean {
  return Array.from(e.dataTransfer.types).includes(TRACK_MIME);
}

/** Read from the type of the drag, because its data is hidden until the drop. */
function isSceneTrackDrag(e: DragEvent): boolean {
  return Array.from(e.dataTransfer.types).includes(SCENE_TRACK_MIME);
}

/** Any track head takes the drop. Scene tracks have a drag type of their own (`isSceneTrackDrag`). */
export function startTrackDrag(e: DragEvent, track: Track, group: Group) {
  e.dataTransfer.setData(TRACK_MIME, track.id);
  if (isSceneGroup(group)) e.dataTransfer.setData(SCENE_TRACK_MIME, '');
  e.dataTransfer.effectAllowed = 'move';
}

/** The group that marks the drop position. Shared by the heads of all views. */
const useReorderTarget = create<{ groupId: string | null }>(() => ({ groupId: null }));

/** Also after Escape or a drop outside of all heads. */
export function endTrackDrag() {
  useReorderTarget.setState({ groupId: null });
}

/** Scene groups always come after the others, so a track over the other list stops at the divider. */
function landingGroupId(show: Show, draggedScene: boolean, over: Group): string | undefined {
  if (isSceneGroup(over) === draggedScene) return over.id;
  return draggedScene ? show.sceneGroups[0]?.id : show.groups.at(-1)?.id;
}

/**
 * The drag, the drop and the context menu of a track head. Reordering moves the group in every program. Put
 * `handlers` on the root of the head and render `GroupMenu` while `menuAt` is set.
 */
export function useTrackHeader(track: Track, group: Group) {
  const select = useUiStore((s) => s.select);
  const reorderTarget = useReorderTarget((s) => s.groupId === group.id);
  const [menuAt, setMenuAt] = useState<{ x: number; y: number } | null>(null);
  const landing = (e: DragEvent) => {
    const show = engineState()?.show;
    return show && landingGroupId(show, isSceneTrackDrag(e), group);
  };
  const hover = (e: DragEvent) => {
    if (!isTrackDrag(e)) return;
    e.preventDefault();
    e.dataTransfer.dropEffect = 'move';
    const groupId = landing(e) ?? null;
    if (useReorderTarget.getState().groupId !== groupId) useReorderTarget.setState({ groupId });
  };

  return {
    reorderTarget,
    menuAt,
    closeMenu: () => setMenuAt(null),
    handlers: {
      onDragEnter: hover,
      onDragOver: hover,
      onDragLeave: (e: DragEvent) => {
        if (e.currentTarget.contains(e.relatedTarget as Node)) return;
        // The next head sets its target on its next dragover.
        endTrackDrag();
      },
      onDrop: (e: DragEvent) => {
        endTrackDrag();
        if (!isTrackDrag(e)) return;
        e.preventDefault();
        const state = engineState();
        const draggedTrackId = e.dataTransfer.getData(TRACK_MIME);
        if (!state || !draggedTrackId || draggedTrackId === track.id) return;
        const { show } = state;
        const draggedTrack = show.programs
          .flatMap((program) => program.tracks)
          .find((item) => item.id === draggedTrackId);
        const dragged = groupOfTrack(show, draggedTrack);
        if (!dragged) return;
        const landingId = landingGroupId(show, isSceneGroup(dragged), group);
        const list = isSceneGroup(dragged) ? show.sceneGroups : show.groups;
        const index = list.findIndex((item) => item.id === landingId);
        if (index >= 0 && landingId !== dragged.id) commands.moveGroup(dragged.id, index);
        select({ kind: 'group', groupId: dragged.id });
      },
      onContextMenu: (e: ReactMouseEvent) => {
        e.preventDefault();
        e.stopPropagation();
        select({ kind: 'group', groupId: track.groupId });
        setMenuAt({ x: e.clientX, y: e.clientY });
      },
    },
  };
}
