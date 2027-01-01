import type { DragEvent } from 'react';
import { INSTANCE_MIME } from '../../lib/dragTypes';
import type { ContextMenuItem } from '../../molecules/ContextMenu';
import { useUiStore } from '../../state/uiStore';

/** The menu entry that opens the capability in `monitor`. */
export function fxChainItem(fixtureId: string, instanceId: string): ContextMenuItem {
  return {
    label: 'Open in Monitor',
    onSelect: () => useUiStore.getState().showInFxChain(fixtureId, instanceId),
  };
}

/** For the FX Chain. */
export function startInstanceDrag(e: DragEvent, instanceId: string) {
  e.dataTransfer.setData(INSTANCE_MIME, instanceId);
  e.dataTransfer.effectAllowed = 'copy';
}
