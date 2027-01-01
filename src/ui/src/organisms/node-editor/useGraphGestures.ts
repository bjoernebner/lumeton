import {
  useState,
  type Dispatch,
  type PointerEvent as ReactPointerEvent,
  type SetStateAction,
} from 'react';
import { ShortcutLayer, useShortcut } from '../../keyboard/shortcuts';
import { holdsCommandKey } from '../../lib/commandKey';
import { DRAG_THRESHOLD_PX } from '../../lib/dragThreshold';
import { isCanvasCard, type GraphCard, type PinEnd } from '../../show/effectGraph';
import { commands } from '../../state/commands';
import { lockStopsDrag } from '../../state/lock';
import { useUiStore } from '../../state/uiStore';
import type { GraphGesture } from './graphGesture';
import type { GraphModel } from './graphModel';
import {
  NO_WIRE,
  inputOf,
  inputsFor,
  plugWire,
  refusalOf,
  replugWire,
  resultOf,
  resultsFor,
  type WireInHand,
} from './graphWiring';
import { cardWorldSize, type Point } from './nodeEditorGeometry';
import { pinOfKey } from './pinKey';
import type { GraphLayout } from './useGraphLayout';
import type { NodeSearchControl } from './useNodeSearch';

const clientOf = (e: ReactPointerEvent): Point => ({ x: e.clientX, y: e.clientY });

/** In any direction. */
export function marqueeBox(a: Point, b: Point) {
  return {
    left: Math.min(a.x, b.x),
    top: Math.min(a.y, b.y),
    width: Math.abs(b.x - a.x),
    height: Math.abs(b.y - a.y),
  };
}

/** The whole row of an input counts as its pin. */
function pinKeyUnder(element: Element | null): string | undefined {
  const pin = element?.closest<HTMLElement>('[data-pin-key], [data-pin-row]');
  return pin?.dataset.pinKey ?? pin?.dataset.pinRow;
}

/**
 * The pointer on the graph: panning, the marquee, moving cards, sorting Controls and drawing wires. A wire is
 * drawn by a drag or by two clicks. A drag from a wired input takes the wire off; one from a free input draws
 * a wire back to a result.
 *
 * With `readOnly` only selecting, panning and the marquee work.
 */
export function useGraphGestures({
  graph,
  layout,
  gesture,
  setGesture,
  selectedNodeIds,
  selectWire,
  search,
  readOnly,
}: {
  graph: GraphModel;
  layout: GraphLayout;
  gesture: GraphGesture | null;
  setGesture: Dispatch<SetStateAction<GraphGesture | null>>;
  selectedNodeIds: readonly string[];
  selectWire: (wireId: string | null) => void;
  search: NodeSearchControl;
  readOnly: boolean;
}) {
  const { canvasRef, clientToWorld } = layout;
  const selectGraphNode = useUiStore((s) => s.selectGraphNode);
  const selectGraphNodes = useUiStore((s) => s.selectGraphNodes);
  const toggleGraphNode = useUiStore((s) => s.toggleGraphNode);
  /** The start of a wire drawn by two clicks. */
  const [clickedResult, setClickedResult] = useState<PinEnd | null>(null);
  /** To explain why a pin does not accept the wire. */
  const [hoveredPin, setHoveredPin] = useState<{ key: string; client: Point } | null>(null);

  const wire = gesture?.kind === 'wire' ? gesture : null;
  // A press on a wired input may still be a click.
  const wireFrom = clickedResult ?? (wire && (wire.armed || !wire.detached) ? wire.from : null);
  const wireInto = gesture?.kind === 'wireBack' && gesture.armed ? gesture.into : null;
  const wireInHand: WireInHand = {
    from: wireFrom,
    goesInto: wireFrom ? inputsFor(graph, wireFrom) : NO_WIRE.goesInto,
    comesFrom: wireInto ? resultsFor(graph, wireInto) : NO_WIRE.comesFrom,
  };

  // Before the general Escape, which clears the selection.
  const cancellable = gesture !== null && gesture.kind !== 'pan' && gesture.kind !== 'moveCards';
  useShortcut(
    ShortcutLayer.transient,
    (e) => {
      if (e.code !== 'Escape') return false;
      if (cancellable) setGesture(null);
      setClickedResult(null);
      setHoveredPin(null);
      return true;
    },
    { enabled: cancellable || clickedResult !== null },
  );

  const begin = (e: ReactPointerEvent) => ({
    pointerId: e.pointerId,
    startClient: clientOf(e),
    armed: false,
  });

  const pressCard = (card: GraphCard, e: ReactPointerEvent) => {
    // The context menu selects the card itself.
    if (e.button === 2) return;
    selectWire(null);
    const selected = selectedNodeIds.includes(card.id);
    if (holdsCommandKey(e)) {
      toggleGraphNode(card.id);
      return;
    }
    if (!selected) selectGraphNode(card.id);
    if (e.button !== 0 || readOnly) return;
    if (card.control) {
      setGesture({ ...begin(e), kind: 'sortControl', nodeId: card.id, deltaY: 0 });
      return;
    }
    if (!isCanvasCard(card)) return;
    // Only free cards can be moved.
    const moved = (selected ? selectedNodeIds : [card.id])
      .flatMap((id) => graph.cardById.get(id) ?? [])
      .filter(isCanvasCard);
    // Capturing the pointer now would keep a double-click from the card.
    setGesture({
      ...begin(e),
      kind: 'moveCards',
      origins: new Map(moved.map((item) => [item.id, layout.canvasPositionOf(item)])),
      grabbedId: card.id,
      delta: { x: 0, y: 0 },
      restingSockets: {},
    });
  };

  const pressResult = (from: PinEnd, e: ReactPointerEvent) => {
    if (e.button !== 0) return;
    selectGraphNode(from.nodeId);
    if (readOnly) return;
    selectWire(null);
    setClickedResult(null);
    const current = clientToWorld(e.clientX, e.clientY);
    setGesture({ ...begin(e), kind: 'wire', from, detached: null, current });
  };

  const pressInput = (into: PinEnd, e: ReactPointerEvent) => {
    if (e.button !== 0) return;
    selectWire(null);
    if (readOnly) {
      selectGraphNode(into.nodeId);
      return;
    }
    if (clickedResult) {
      selectGraphNode(into.nodeId);
      plugWire(graph, clickedResult, into);
      setClickedResult(null);
      return;
    }
    const current = clientToWorld(e.clientX, e.clientY);
    const plugged = graph.wires.find(
      (item) => item.into.nodeId === into.nodeId && item.into.pin === into.pin,
    );
    if (plugged) {
      setGesture({ ...begin(e), kind: 'wire', from: plugged.from, detached: plugged, current });
      return;
    }
    selectGraphNode(into.nodeId);
    setGesture({ ...begin(e), kind: 'wireBack', into, current });
  };

  // Everything else stops its events, so this is a press on the empty canvas.
  const pressCanvas = (e: ReactPointerEvent<HTMLDivElement>) => {
    if (e.button === 1) {
      e.preventDefault();
      e.currentTarget.setPointerCapture(e.pointerId);
      const startScroll = { x: e.currentTarget.scrollLeft, y: e.currentTarget.scrollTop };
      setGesture({ ...begin(e), armed: true, kind: 'pan', startScroll });
      return;
    }
    if (e.button !== 0) return;
    if (clickedResult) {
      setClickedResult(null);
      setGesture(null);
      return;
    }
    const at = clientToWorld(e.clientX, e.clientY);
    const toggles = holdsCommandKey(e);
    setGesture({ ...begin(e), kind: 'marquee', start: at, current: at, toggles });
  };

  const trackHoveredPin = (e: ReactPointerEvent) => {
    if (!clickedResult && !wireInto && !wire?.armed) {
      if (hoveredPin) setHoveredPin(null);
      return;
    }
    const key = pinKeyUnder(document.elementFromPoint(e.clientX, e.clientY));
    setHoveredPin(key ? { key, client: clientOf(e) } : null);
  };

  /** Captures the pointer once the drag distance is reached. */
  const armed = (held: GraphGesture, distance: number) => {
    if (held.armed) return true;
    if (distance < DRAG_THRESHOLD_PX) return false;
    // While locked nothing can be edited.
    if (held.kind !== 'marquee' && lockStopsDrag()) {
      setGesture(null);
      return false;
    }
    canvasRef.current?.setPointerCapture(held.pointerId);
    return true;
  };

  const onPointerMove = (e: ReactPointerEvent) => {
    trackHoveredPin(e);
    if (!gesture || e.pointerId !== gesture.pointerId) return;
    const delta = { x: e.clientX - gesture.startClient.x, y: e.clientY - gesture.startClient.y };
    const distance = Math.hypot(delta.x, delta.y);
    switch (gesture.kind) {
      case 'pan': {
        const canvas = canvasRef.current;
        if (!canvas) return;
        canvas.scrollLeft = gesture.startScroll.x - delta.x;
        canvas.scrollTop = gesture.startScroll.y - delta.y;
        return;
      }
      case 'marquee': {
        const current = clientToWorld(e.clientX, e.clientY);
        const { start } = gesture;
        if (!armed(gesture, Math.hypot(current.x - start.x, current.y - start.y))) return;
        setGesture({ ...gesture, current, armed: true });
        return;
      }
      case 'moveCards': {
        if (!armed(gesture, distance)) return;
        // As they were before the drag.
        const restingSockets = gesture.armed ? gesture.restingSockets : layout.socketCenters;
        setGesture({ ...gesture, delta, restingSockets, armed: true });
        return;
      }
      case 'sortControl':
        if (!armed(gesture, Math.abs(delta.y))) return;
        setGesture({ ...gesture, deltaY: delta.y, armed: true });
        return;
      case 'wire':
      case 'wireBack':
        if (!armed(gesture, distance)) return;
        setGesture({ ...gesture, current: clientToWorld(e.clientX, e.clientY), armed: true });
        return;
    }
  };

  /** With Ctrl the cards are added, or removed if all of them were selected. */
  const selectInMarquee = (start: Point, end: Point, toggles: boolean) => {
    const box = marqueeBox(start, end);
    const hit = graph.free
      .filter((card) => {
        const { x, y } = layout.positionOf(card);
        const size = cardWorldSize(card, layout.zoom);
        return (
          x + size.w >= box.left &&
          x <= box.left + box.width &&
          y + size.h >= box.top &&
          y <= box.top + box.height
        );
      })
      .map((card) => card.id);
    if (!toggles) selectGraphNodes(hit);
    else if (hit.every((id) => selectedNodeIds.includes(id))) {
      selectGraphNodes(selectedNodeIds.filter((id) => !hit.includes(id)));
    } else selectGraphNodes([...new Set([...selectedNodeIds, ...hit])]);
  };

  const onPointerEnd = (e: ReactPointerEvent) => {
    if (!gesture || e.pointerId !== gesture.pointerId) return;
    setGesture(null);
    setHoveredPin(null);
    const target = document.elementFromPoint(e.clientX, e.clientY);
    const pin = pinOfKey(pinKeyUnder(target));
    const onBareCanvas =
      target !== null &&
      canvasRef.current?.contains(target) === true &&
      target.closest('.graph-node') === null;
    switch (gesture.kind) {
      case 'pan':
        return;
      case 'marquee':
        selectWire(null);
        if (gesture.armed) selectInMarquee(gesture.start, gesture.current, gesture.toggles);
        else selectGraphNodes([]);
        return;
      case 'moveCards': {
        const { startClient } = gesture;
        const delta = { x: e.clientX - startClient.x, y: e.clientY - startClient.y };
        if (gesture.armed) layout.dropCards(layout.landingAfter(gesture, delta));
        return;
      }
      case 'sortControl':
        if (gesture.armed && layout.rail.dropPlace !== null) {
          commands.reorderEffectControls(graph.effect.id, gesture.nodeId, layout.rail.dropPlace);
        }
        return;
      case 'wire': {
        const { from, detached, current } = gesture;
        if (!gesture.armed) {
          if (detached) {
            selectWire(detached.id);
            selectGraphNodes([]);
          } else setClickedResult(from);
          return;
        }
        const into = pin?.direction === 'in' ? pin : null;
        const kind = resultOf(graph, from)?.kind;
        if (detached) replugWire(graph, detached, into);
        else if (into) plugWire(graph, from, into);
        // The search offers the nodes that accept the wire.
        else if (onBareCanvas && kind) {
          const held = { direction: 'takes' as const, from, kind };
          search.open({ screen: clientOf(e), place: current, wire: held });
        }
        return;
      }
      case 'wireBack': {
        if (!gesture.armed) return;
        const { into, current } = gesture;
        const kind = inputOf(graph, into)?.kind;
        if (pin?.direction === 'out') plugWire(graph, pin, into);
        else if (onBareCanvas && kind) {
          const held = { direction: 'gives' as const, into, kind };
          search.open({ screen: clientOf(e), place: current, wire: held });
        }
        return;
      }
    }
  };

  const hovered = hoveredPin && pinOfKey(hoveredPin.key);
  const refusal =
    hovered?.direction === 'in' && wireFrom
      ? refusalOf(graph, wireFrom, hovered)
      : hovered?.direction === 'out' && wireInto
        ? refusalOf(graph, hovered, wireInto)
        : undefined;

  return {
    wireInHand,
    /** Null if the pin accepts it or no wire is drawn. */
    refusal: refusal && hoveredPin ? { ...refusal, at: hoveredPin.client } : null,
    /** A move of cards goes on. */
    dropWire: () => {
      if (gesture?.kind === 'wire' || gesture?.kind === 'wireBack') setGesture(null);
      setClickedResult(null);
    },
    pressCard,
    pressResult,
    pressInput,
    pressCanvas,
    onPointerMove,
    onPointerEnd,
  };
}
