import { GRAPH_ZOOM, clampZoomPct } from '../../lib/viewZoom';
import { effectOrFirst } from '../../show/showLookup';
import { connectedStores } from '../connectedStores';
import { openLibraryEffectOf } from '../engineStore';
import { graphNodeIdsOf } from '../selection';
import type { UiSlice } from '../uiStore';
import { selectionShownBy } from './selectionSlice';

export interface GraphSlice {
  setGraphZoomPct: (pct: number) => void;
  selectGraphNode: (nodeId: string | null) => void;
  selectGraphNodes: (nodeIds: readonly string[]) => void;
  /** For Shift-click. */
  toggleGraphNode: (nodeId: string) => void;
}

export const createGraphSlice: UiSlice<GraphSlice> = (set, get) => ({
  setGraphZoomPct: (pct) => set({ graphZoomPct: clampZoomPct(pct, GRAPH_ZOOM) }),
  selectGraphNode: (nodeId) => get().selectGraphNodes(nodeId ? [nodeId] : []),
  // The library effect if one is open, else the open effect.
  selectGraphNodes: (nodeIds) => {
    const published = connectedStores()?.engine.getState();
    const { openEffectId, openLibraryEffectId, select } = get();
    const effect =
      published &&
      (openLibraryEffectOf(published, openLibraryEffectId) ??
        effectOrFirst(published.show, openEffectId));
    select(effect && nodeIds.length > 0 ? { kind: 'nodes', effectId: effect.id, nodeIds } : null);
  },
  toggleGraphNode: (nodeId) => {
    const current = graphNodeIdsOf(selectionShownBy(get()));
    get().selectGraphNodes(
      current.includes(nodeId) ? current.filter((id) => id !== nodeId) : [...current, nodeId],
    );
  },
});
