import { useRef, type PointerEvent as ReactPointerEvent } from 'react';
import { isTypingTarget, ShortcutLayer, useShortcut } from '../../keyboard/shortcuts';
import { EDIT_KEYS, isEditKey } from '../../lib/keyCommands';
import { useClipboardStore } from '../../state/clipboardStore';
import { commands } from '../../state/commands';
import { useUiStore } from '../../state/uiStore';
import { duplicateNodes, pasteNodes } from './addNodeCopies';
import { removableIds, type GraphModel } from './graphModel';
import { OUTPUT_ROOM, canvasOfWorld, type Point } from './nodeEditorGeometry';
import type { GraphLayout } from './useGraphLayout';

/**
 * The keys of the graph. Tab and paste act at the pointer while it is over the canvas, which the returned
 * handlers track. From a library effect nodes can only be copied.
 */
export function useGraphKeys({
  graph,
  layout,
  selectedNodeIds,
  selectedWireId,
  selectWire,
  openSearchAt,
  readOnly,
}: {
  graph: GraphModel;
  layout: GraphLayout;
  selectedNodeIds: readonly string[];
  selectedWireId: string | null;
  selectWire: (wireId: string | null) => void;
  openSearchAt: (client: Point) => void;
  readOnly: boolean;
}) {
  const { effect, catalog } = graph;
  const { canvasRef, clientToWorld } = layout;
  const selectGraphNodes = useUiStore((s) => s.selectGraphNodes);
  const pointerOnCanvas = useRef<Point | null>(null);

  // Elsewhere Tab moves the focus.
  useShortcut(ShortcutLayer.center, (e) => {
    const pointer = pointerOnCanvas.current;
    if (e.key !== 'Tab' || e.ctrlKey || e.metaKey || e.altKey || !pointer) return false;
    if (readOnly || isTypingTarget(e.target)) return false;
    openSearchAt(pointer);
    return true;
  });

  useShortcut(ShortcutLayer.center, (e) => {
    if (!isEditKey(e, EDIT_KEYS.delete)) return false;
    if (readOnly || isTypingTarget(e.target)) return false;
    if (selectedWireId) {
      const wire = graph.wires.find((item) => item.id === selectedWireId);
      if (!wire) return false;
      commands.disconnectPin(effect.id, wire.into.nodeId, wire.into.pin);
      selectWire(null);
      return true;
    }
    const nodeIds = removableIds(graph, selectedNodeIds);
    if (nodeIds.length === 0) return false;
    commands.removeGraphNodes(effect.id, nodeIds);
    selectGraphNodes([]);
    return true;
  });

  /** Without the part below the Output. */
  const middleOfView = (): Point => {
    const rect = canvasRef.current?.getBoundingClientRect();
    if (!rect) return { x: 0, y: 0 };
    return { x: rect.left + (rect.width - OUTPUT_ROOM) / 2, y: rect.top + rect.height / 2 };
  };

  useShortcut(ShortcutLayer.center, (e) => {
    if (isTypingTarget(e.target)) return false;
    if (isEditKey(e, EDIT_KEYS.paste)) {
      const copied = useClipboardStore.getState().content;
      if (readOnly || copied?.kind !== 'nodes') return false;
      const pointer = pointerOnCanvas.current;
      const spot = pointer ?? middleOfView();
      const at = canvasOfWorld(clientToWorld(spot.x, spot.y));
      pasteNodes(effect, catalog, copied, { at, centered: pointer === null });
      return true;
    }
    const nodeIds = removableIds(graph, selectedNodeIds);
    if (nodeIds.length === 0) return false;
    if (isEditKey(e, EDIT_KEYS.copy)) {
      commands.copyGraphNodes(effect, nodeIds);
      return true;
    }
    if (readOnly) return false;
    if (isEditKey(e, EDIT_KEYS.cut)) {
      commands.copyGraphNodes(effect, nodeIds);
      commands.removeGraphNodes(effect.id, nodeIds);
      return true;
    }
    if (isEditKey(e, EDIT_KEYS.duplicate)) {
      duplicateNodes(effect, catalog, nodeIds);
      return true;
    }
    return false;
  });

  return {
    onPointerMove: (e: ReactPointerEvent) => {
      pointerOnCanvas.current = { x: e.clientX, y: e.clientY };
    },
    onPointerLeave: () => {
      pointerOnCanvas.current = null;
    },
  };
}
