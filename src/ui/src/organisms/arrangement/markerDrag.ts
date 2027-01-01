import type { PointerEvent as ReactPointerEvent } from 'react';
import { useHeldDraft } from '../../state/useHeldDraft';
import { DRAG_THRESHOLD_PX } from '../../lib/dragThreshold';
import type { ContextMenuItem } from '../../molecules/ContextMenu';
import type { Marker, Program } from '../../protocol/wireTypes';
import { isStartMarker } from '../../show/programMarkers';
import { mapWithoutSegmentAt, timelineSnap, type TempoMap } from '../../show/tempoMap';
import { commands } from '../../state/commands';
import { markerFieldId, type MarkerValue } from '../../state/commands/programMarkers';
import { lockStopsDrag } from '../../state/lock';
import { useUiStore } from '../../state/uiStore';

/** The dragged marker and its current beat. */
interface MarkerDraft {
  id: string;
  beat: number;
}

function selectMarker(programId: string, markerId: string) {
  useUiStore.getState().select({ kind: 'marker', programId, markerId });
}

/**
 * Selects and drags markers. A marker snaps like a clip, but to the grid without itself, so it never snaps to
 * its own bars. The start marker cannot be dragged.
 */
export function useMarkerDrag(program: Program, map: TempoMap, beatPx: number) {
  const { draft, setDraft, hold } = useHeldDraft<MarkerDraft>();

  const begin = (e: ReactPointerEvent<HTMLElement>, marker: Marker) => {
    if (e.button !== 0) return;
    e.stopPropagation();
    selectMarker(program.id, marker.id);
    if (isStartMarker(marker)) return;
    // On the window, because the text of the marker moves in the DOM during the drag, which would end a
    // pointer capture.
    const pointerId = e.pointerId;
    const originX = e.clientX;
    let moved = false;
    let landed = marker.beat;
    const without = mapWithoutSegmentAt(map, marker.beat);
    const snap = (beat: number, quarter: boolean) => timelineSnap(without, beatPx, quarter)(beat);
    const move = (ev: PointerEvent) => {
      if (ev.pointerId !== pointerId) return;
      const dx = ev.clientX - originX;
      if (!moved && Math.abs(dx) < DRAG_THRESHOLD_PX) return;
      if (!moved && lockStopsDrag()) {
        end();
        return;
      }
      moved = true;
      landed = Math.max(0, snap(marker.beat + dx / beatPx, ev.altKey));
      setDraft({ id: marker.id, beat: landed });
    };
    const up = (ev: PointerEvent) => {
      if (ev.pointerId !== pointerId) return;
      end();
      if (!moved || landed === marker.beat) {
        setDraft(null);
        return;
      }
      commands.moveMarker(program.id, marker.id, landed, hold({ id: marker.id, beat: landed }));
    };
    const cancel = (ev: PointerEvent) => {
      if (ev.pointerId !== pointerId) return;
      end();
      setDraft(null);
    };
    function end() {
      window.removeEventListener('pointermove', move);
      window.removeEventListener('pointerup', up);
      window.removeEventListener('pointercancel', cancel);
    }
    window.addEventListener('pointermove', move);
    window.addEventListener('pointerup', up);
    window.addEventListener('pointercancel', cancel);
  };

  /** The draft counts while the marker is dragged. */
  const beatOf = (marker: Marker) => (draft?.id === marker.id ? draft.beat : marker.beat);
  return { begin, beatOf };
}

export type MarkerDrag = ReturnType<typeof useMarkerDrag>;

export interface StripMenu {
  x: number;
  y: number;
  items: ContextMenuItem[];
}

/**
 * Adds a marker at the grid line under the pointer, or on the quarter beat with Alt. If a marker is there
 * already, its name field opens.
 */
export function addMarkerMenuItems(
  program: Program,
  map: TempoMap,
  beatPx: number,
  beat: number,
  quarter: boolean,
): ContextMenuItem[] {
  const at = Math.max(0, timelineSnap(map, beatPx, quarter)(beat));
  const lying = program.markers.find((marker) => marker.beat === at);
  return [
    {
      label: 'Add Marker',
      onSelect: () =>
        lying ? openMarkerField(program.id, lying.id, 'name') : commands.addMarker(program.id, at),
    },
  ];
}

/** Also selects the marker. */
export function openMarkerField(programId: string, markerId: string, value: MarkerValue) {
  selectMarker(programId, markerId);
  useUiStore.getState().startInlineRename(markerFieldId(markerId, value));
}

/** The start marker cannot be deleted. */
export function markerMenuItems(programId: string, marker: Marker): ContextMenuItem[] {
  const open = (value: MarkerValue) => () => openMarkerField(programId, marker.id, value);
  const remove: ContextMenuItem[] = isStartMarker(marker)
    ? []
    : [
        {
          label: 'Delete',
          deletes: true,
          onSelect: () => commands.removeMarker(programId, marker.id),
        },
      ];
  return [
    { label: 'Rename', onSelect: open('name') },
    { label: 'Edit Tempo', onSelect: open('tempo') },
    { label: 'Edit Meter', onSelect: open('meter') },
    ...remove,
  ];
}
