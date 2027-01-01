import { PATCH_MIME } from '../lib/dragTypes';

type DragEvent = { dataTransfer: DataTransfer };

/**
 * What is dragged onto the DMX map: fixtures in the order of the list, or a fixture type to patch. The map
 * marks `channelCount` addresses for each.
 */
export type PatchDrag =
  | { kind: 'fixtures'; fixtures: readonly { fixtureId: string; channelCount: number }[] }
  | { kind: 'fixtureType'; fixtureTypeId: string; channelCount: number };

// A dragover can read only the types of the payload, but the map needs the number of channels, so the current
// drag is kept here.
let inFlight: PatchDrag | null = null;
window.addEventListener('dragend', () => {
  inFlight = null;
});

export function startPatchDrag(e: DragEvent, drag: PatchDrag) {
  e.dataTransfer.setData(PATCH_MIME, drag.kind);
  inFlight = drag;
}

export function patchDragOf(e: DragEvent): PatchDrag | null {
  return Array.from(e.dataTransfer.types).includes(PATCH_MIME) ? inFlight : null;
}
