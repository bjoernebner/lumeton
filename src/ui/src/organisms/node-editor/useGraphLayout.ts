import { useCallback, useMemo, useRef, useState } from 'react';
import { isCanvasCard, type GraphCard, type PinEnd } from '../../show/effectGraph';
import { commands } from '../../state/commands';
import { landingOf } from './cardPlacement';
import type { CardMove, GraphGesture } from './graphGesture';
import type { GraphModel } from './graphModel';
import {
  OUTPUT_ROOM,
  OUTPUT_TOP,
  WORLD_PAD,
  cardWorldSize,
  estimateNodeHeight,
  pinRows,
  socketSpot,
  worldOfCanvas,
  type PinDirection,
  type Point,
} from './nodeEditorGeometry';
import { pinKey } from './pinKey';
import { railLayout } from './railLayout';
import { useGraphCamera, useGraphZoom } from './useGraphCamera';
import { useSocketCenters } from './useSocketCenters';

const NO_POSITIONS: Readonly<Record<string, Point>> = {};
const WIRE_END_ROOM = 40;

/**
 * The positions of cards and sockets. An effect stores canvas positions, which start right of the rail
 * (`canvasPositionOf`); everything is drawn in world positions (`worldOfCanvas`). During a drag `positionOf`
 * follows the pointer.
 */
export function useGraphLayout(
  graph: GraphModel,
  gesture: GraphGesture | null,
  selectedNodeId: string | null,
) {
  const { effect } = graph;
  const canvasRef = useRef<HTMLDivElement>(null);
  const worldRef = useRef<HTMLDivElement>(null);
  const railRef = useRef<HTMLDivElement>(null);
  const outputRef = useRef<HTMLDivElement>(null);
  /** Changes with every scroll of canvas or rail, because wires from the rail depend on both. */
  const [scrollTick, setScrollTick] = useState(0);
  /**
   * Positions that were sent but not published yet. They end when the effect changes or the engine refuses
   * the move, because a refusal publishes nothing.
   */
  const [dropped, setDropped] = useState<{
    effect: object;
    positions: Record<string, Point>;
  } | null>(null);
  const pending = dropped?.effect === effect ? dropped.positions : NO_POSITIONS;

  const zoom = useGraphZoom();
  const scale = zoom.pct / 100;
  const moving = gesture?.kind === 'moveCards' && gesture.armed ? gesture : null;
  const sorting = gesture?.kind === 'sortControl' && gesture.armed ? gesture : null;
  const rail = useMemo(() => railLayout(graph.controls, sorting), [graph.controls, sorting]);

  const canvasPositionOf = useCallback(
    (card: GraphCard): Point => pending[card.id] ?? card.position ?? { x: 0, y: 0 },
    [pending],
  );
  const restingCards = useMemo(
    () => graph.free.map((card) => ({ card, at: worldOfCanvas(canvasPositionOf(card)) })),
    [graph.free, canvasPositionOf],
  );
  const positionOf = (card: GraphCard): Point => {
    const origin = moving?.origins.get(card.id);
    if (!moving || !origin) return worldOfCanvas(canvasPositionOf(card));
    return worldOfCanvas({
      x: origin.x + moving.delta.x / scale,
      y: origin.y + moving.delta.y / scale,
    });
  };

  const outputHeight = graph.output ? estimateNodeHeight(pinRows(graph.output)) : 0;
  const camera = useGraphCamera({
    canvasRef,
    cards: restingCards,
    outputHeight,
    selectedNodeId,
    pointerHeld: gesture !== null,
  });
  const { origin, viewportSize } = camera;
  const socketCenters = useSocketCenters({
    worldRef,
    railRef,
    outputRef,
    cards: graph.cards,
    zoomScale: scale,
    selectedNodeId,
    draggingNodeId: moving?.grabbedId ?? sorting?.nodeId ?? null,
    pendingPos: pending,
    scrollTick,
    worldOrigin: origin,
    railTops: rail.tops,
    viewportSize,
  });

  /** In the world, including a running drag. */
  const socketOf = (end: PinEnd, direction: PinDirection): Point => {
    const measured = socketCenters[pinKey(end, direction)];
    const card = graph.cardById.get(end.nodeId);
    if (measured && !moving?.origins.has(end.nodeId)) return measured;
    if (!card || !isCanvasCard(card)) return measured ?? { x: 0, y: 0 };
    return socketSpot(card, end.pin, direction, positionOf(card), zoom);
  };

  const canvasEdge = { x: -origin.x / scale, y: -origin.y / scale };
  /** At rest, on the canvas. */
  const othersThan = (except: ReadonlyMap<string, unknown>) =>
    graph.free
      .filter((card) => !except.has(card.id))
      .map((card) => ({ card, at: canvasPositionOf(card) }));
  /** `delta` in screen px. */
  const landingAfter = (move: CardMove, delta: Point) => {
    const moved = [...move.origins].flatMap(([id, at]) => {
      const card = graph.cardById.get(id);
      return card ? [{ card, at }] : [];
    });
    const inWorld = { x: delta.x / scale, y: delta.y / scale };
    return landingOf(moved, move.grabbedId, inWorld, othersThan(move.origins), zoom, canvasEdge);
  };

  const dropCards = (positions: Record<string, Point>) => {
    commands.setNodeCanvasPositions(effect.id, positions, () => setDropped(null));
    setDropped({ effect, positions: { ...pending, ...positions } });
  };

  let top = Infinity;
  let right = 0;
  let bottom = 0;
  for (const card of graph.free) {
    const { x, y } = positionOf(card);
    const size = cardWorldSize(card, zoom);
    top = Math.min(top, y);
    right = Math.max(right, x + size.w);
    bottom = Math.max(bottom, y + size.h);
  }
  if (gesture?.kind === 'wire') {
    right = Math.max(right, gesture.current.x + WIRE_END_ROOM);
    bottom = Math.max(bottom, gesture.current.y + WIRE_END_ROOM);
  }
  // The world covers at least the view, plus the width of the Output, so every card can be scrolled out from
  // under it. Not needed if all cards are lower than the Output.
  const clearOfOutput =
    origin.y + top * scale >= OUTPUT_TOP + outputHeight &&
    origin.y + bottom * scale + WORLD_PAD <= viewportSize.h;
  const rightRoom = WORLD_PAD + (clearOfOutput ? 0 : OUTPUT_ROOM);
  const worldSize = {
    w: Math.max((viewportSize.w - origin.x) / scale, right + rightRoom / scale),
    h: Math.max((viewportSize.h - origin.y) / scale, bottom + WORLD_PAD / scale),
  };

  return {
    canvasRef,
    worldRef,
    railRef,
    outputRef,
    onScroll: () => setScrollTick((tick) => tick + 1),
    ...camera,
    zoom,
    scale,
    rail,
    worldSize,
    /** Null while nothing is moved. */
    moving,
    canvasPositionOf,
    restingCards,
    positionOf,
    socketCenters,
    socketOf,
    canvasEdge,
    landingAfter,
    dropCards,
  };
}

export type GraphLayout = ReturnType<typeof useGraphLayout>;
