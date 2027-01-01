import { useId, type MouseEvent as ReactMouseEvent } from 'react';
import { cx } from '../../lib/cx';
import type { GraphWire } from '../../show/effectGraph';
import type { GraphModel } from './graphModel';
import { boxNearWire, routeWires, wireCurve } from './graphWireRoutes';
import { cardFootprint, type Box, type PlacedCard, type Point } from './nodeEditorGeometry';
import { pinKey } from './pinKey';
import type { GraphLayout } from './useGraphLayout';

/** The gap between a wire and the edge of a card it runs under, in screen px. */
const WIRE_BREAK_PX = 4;
/** Between parallel wires, in screen px. */
const WIRE_SPACING_PX = 6;
/** The size of a wire's mask in world px, larger than any graph. */
const MASK_REACH = 100_000;

/** All free cards except those the wire connects. */
function boxesInTheWay(wire: GraphWire, boxes: ReadonlyMap<string, Box>): Box[] {
  return [...boxes].flatMap(([id, box]) =>
    id === wire.from.nodeId || id === wire.into.nodeId ? [] : [box],
  );
}

/**
 * The path of each wire by id. While cards are moved, only their own wires follow, as plain curves; all are
 * routed again after the drop.
 */
function wirePaths(
  wires: readonly GraphWire[],
  restingBoxes: ReadonlyMap<string, Box>,
  { moving, socketOf, scale }: GraphLayout,
): ReadonlyMap<string, string> {
  /** For a moved card its position before the move. */
  const restingSocket = (end: GraphWire['from'], direction: 'in' | 'out') =>
    (moving?.origins.has(end.nodeId) ? moving.restingSockets[pinKey(end, direction)] : null) ??
    socketOf(end, direction);
  const routed = routeWires(
    wires.map((wire) => ({
      id: wire.id,
      source: pinKey(wire.from, 'out'),
      from: restingSocket(wire.from, 'out'),
      to: restingSocket(wire.into, 'in'),
      obstacles: boxesInTheWay(wire, restingBoxes),
    })),
    WIRE_SPACING_PX / scale,
  );
  for (const { id, from, into } of wires) {
    if (moving?.origins.has(from.nodeId) || moving?.origins.has(into.nodeId)) {
      routed.set(id, wireCurve(socketOf(from, 'out'), socketOf(into, 'in')));
    }
  }
  return routed;
}

function WireLine({
  d,
  selected,
  dead,
  mask,
}: {
  d: string;
  selected: boolean;
  dead: boolean;
  mask?: string;
}) {
  return (
    <path
      className={cx('node-wire', dead && 'dead', selected && 'selected')}
      d={d}
      {...(mask ? { mask: `url(#${mask})` } : {})}
    />
  );
}

/**
 * The wires below the cards. Where a wire runs under a card it is cut before the edge, so it does not seem to
 * end there. The wires of selected cards are drawn above the cards.
 */
export function GraphWires({
  graph,
  layout,
  detached,
  selectedIds,
  selectedWireId,
  onSelectWire,
  onWireContextMenu,
}: {
  graph: GraphModel;
  layout: GraphLayout;
  detached: GraphWire | null;
  selectedIds: ReadonlySet<string>;
  selectedWireId: string | null;
  onSelectWire: (wire: GraphWire) => void;
  onWireContextMenu: (wire: GraphWire, e: ReactMouseEvent) => void;
}) {
  const maskPrefix = useId().replace(/[^a-zA-Z0-9]/g, '');
  const { zoom, scale, worldSize, restingCards, positionOf, socketOf } = layout;
  const footprints = (cards: readonly PlacedCard[]) =>
    new Map(cards.map(({ card, at }) => [card.id, cardFootprint(card, at, zoom)]));
  const drawnBoxes = footprints(graph.free.map((card) => ({ card, at: positionOf(card) })));
  const wires = graph.wires.filter((wire) => wire !== detached);
  const paths = wirePaths(wires, footprints(restingCards), layout);
  const breakGap = WIRE_BREAK_PX / scale;

  const drawn = wires.map((wire, index) => {
    const from = socketOf(wire.from, 'out');
    const to = socketOf(wire.into, 'in');
    return {
      wire,
      d: paths.get(wire.id) ?? wireCurve(from, to),
      over: selectedIds.has(wire.from.nodeId) || selectedIds.has(wire.into.nodeId),
      dead: !graph.liveIds.has(wire.into.nodeId),
      mask: `${maskPrefix}w${index}`,
      breaks: boxesInTheWay(wire, drawnBoxes)
        .map((box) => ({
          x: box.x - breakGap,
          y: box.y - breakGap,
          w: box.w + 2 * breakGap,
          h: box.h + 2 * breakGap,
        }))
        .filter((box) => boxNearWire(box, from, to)),
    };
  });
  const under = drawn.filter((item) => !item.over);
  const over = drawn.filter((item) => item.over);
  return (
    <>
      <svg className="node-wires" width={worldSize.w} height={worldSize.h}>
        <defs>
          {under.map(({ mask, breaks }) =>
            breaks.length > 0 ? (
              <mask
                key={mask}
                id={mask}
                maskUnits="userSpaceOnUse"
                x={-MASK_REACH}
                y={-MASK_REACH}
                width={2 * MASK_REACH}
                height={2 * MASK_REACH}
              >
                <rect
                  x={-MASK_REACH}
                  y={-MASK_REACH}
                  width={2 * MASK_REACH}
                  height={2 * MASK_REACH}
                  fill="white"
                />
                {breaks.map((box, i) => (
                  <rect key={i} x={box.x} y={box.y} width={box.w} height={box.h} fill="black" />
                ))}
              </mask>
            ) : null,
          )}
        </defs>
        {under.map(({ wire, d, dead, mask, breaks }) => (
          <WireLine
            key={wire.id}
            d={d}
            selected={selectedWireId === wire.id}
            dead={dead}
            {...(breaks.length > 0 ? { mask } : {})}
          />
        ))}
        {drawn.map(({ wire, d }) => (
          <path
            key={`hit:${wire.id}`}
            className="node-wire-hit"
            d={d}
            onPointerDown={(e) => {
              e.stopPropagation();
              if (e.button === 0) onSelectWire(wire);
            }}
            onContextMenu={(e) => {
              e.preventDefault();
              e.stopPropagation();
              onWireContextMenu(wire, e);
            }}
          />
        ))}
      </svg>
      {over.length > 0 ? (
        <svg className="node-wires over" width={worldSize.w} height={worldSize.h} aria-hidden>
          {over.map(({ wire, d, dead }) => (
            <WireLine key={wire.id} d={d} selected={selectedWireId === wire.id} dead={dead} />
          ))}
        </svg>
      ) : null}
    </>
  );
}

/** The wire that is being drawn, above the cards. */
export function GraphWirePreview({
  worldSize,
  from,
  to,
}: {
  worldSize: { w: number; h: number };
  from: Point;
  to: Point;
}) {
  return (
    <svg className="node-wires preview" width={worldSize.w} height={worldSize.h} aria-hidden>
      <path className="node-wire-preview" d={wireCurve(from, to)} />
    </svg>
  );
}
