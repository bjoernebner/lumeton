import { useState } from 'react';
import { snapGraphPos } from '../../lib/viewZoom';
import type { ValueKind } from '../../protocol/wireTypes';
import type { PinEnd } from '../../show/effectGraph';
import { commands } from '../../state/commands';
import { useUiStore } from '../../state/uiStore';
import { dropOffset, placementFootprint } from './cardPlacement';
import type { GraphModel } from './graphModel';
import { inputOf } from './graphWiring';
import {
  CARD_GAP_X,
  FIRST_SOCKET_TOP,
  NODE_W,
  canvasOfWorld,
  estimateNodeHeight,
  overviewCardWidth,
  type Point,
} from './nodeEditorGeometry';
import type { GraphLayout } from './useGraphLayout';

/** The wire that the new node will be connected to. */
type SearchWireEnd =
  | { direction: 'takes'; from: PinEnd; kind: ValueKind }
  | { direction: 'gives'; into: PinEnd; kind: ValueKind };

/**
 * `screen` is the place of the panel. `place` is the top left corner of the new card in the world, or its top
 * right corner for a wire into an input.
 */
type SearchState = { screen: Point; place: Point; wire: SearchWireEnd | null };

export function useNodeSearch(graph: GraphModel, layout: GraphLayout) {
  const [state, setState] = useState<SearchState | null>(null);
  const selectGraphNode = useUiStore((s) => s.selectGraphNode);
  const { zoom, scale } = layout;

  /** Adds the node at the nearest free spot. Only the held wire is connected. */
  const pick = (type: string, pin?: string) => {
    if (!state) return;
    const { wire, place } = state;
    setState(null);
    // A card for an input ends at the point instead of starting there.
    const left = wire?.direction === 'gives' ? place.x - NODE_W : place.x;
    const canvas = canvasOfWorld({ x: left, y: place.y });
    const listed = graph.catalog.nodes.find((node) => node.type === type);
    const h = estimateNodeHeight(listed ? listed.pins.length + listed.results.length : 1);
    const w = Math.max(NODE_W, zoom.overview ? overviewCardWidth(zoom.pct) / scale : 0);
    const snapped = snapGraphPos(canvas.x, canvas.y);
    const resting = graph.free.map((card) =>
      placementFootprint(card, layout.canvasPositionOf(card), zoom),
    );
    const offset = dropOffset([{ ...snapped, w, h }], resting, zoom, layout.canvasEdge);
    const id = commands.addGraphNode(
      graph.effect.id,
      type,
      { x: snapped.x + offset.x, y: snapped.y + offset.y },
      wire && pin ? { ...wire, pin } : undefined,
    );
    if (id) selectGraphNode(id);
  };

  return {
    state,
    open: setState,
    /** The new card goes to the left, with its first input at the same height. */
    openForInput: (into: PinEnd) => {
      const input = inputOf(graph, into);
      if (!input) return;
      // Taken from the socket, because the Output has no position in the world.
      const socket = layout.socketOf(into, 'in');
      const place = { x: socket.x - CARD_GAP_X, y: Math.max(0, socket.y - FIRST_SOCKET_TOP) };
      setState({
        screen: layout.worldToClient(place),
        place,
        wire: { direction: 'gives', into, kind: input.kind },
      });
    },
    pick,
    dropWire: () => setState((open) => open && { ...open, wire: null }),
    close: () => setState(null),
  };
}

export type NodeSearchControl = ReturnType<typeof useNodeSearch>;
