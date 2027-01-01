import { LAYOUT_COLUMN, estimateNodeHeight, pinRows, type Point } from './nodeEditorGeometry';
import { isCanvasCard, isOutputCard, type GraphCard, type GraphWire } from '../../show/effectGraph';
import { snapGraphPos } from '../../lib/viewZoom';

const ROW_GAP = 36;
/** Between a card and a passing wire. */
const LANE_GAP = 24;
/** Between two passing wires. */
const LANE_STEP = 12;
const ORIGIN_X = 40;
const ORIGIN_Y = 48;
/** Each goes left to right and back. */
const ORDER_SWEEPS = 4;

function cardHeight(card: GraphCard): number {
  return estimateNodeHeight(pinRows(card));
}

/** The longest path from a source. The number of rounds is limited in case of a cycle. */
function assignLayers(nodes: GraphCard[], edges: GraphWire[]): Map<string, number> {
  const depth = new Map<string, number>();
  for (const n of nodes) depth.set(n.id, 0);

  let changed = true;
  let guard = 0;
  while (changed && guard++ < nodes.length + 2) {
    changed = false;
    // In a fixed order, so the result is always the same.
    for (const e of edges) {
      const fromD = depth.get(e.from.nodeId) ?? 0;
      const toD = depth.get(e.into.nodeId) ?? 0;
      const next = fromD + 1;
      if (next > toD) {
        depth.set(e.into.nodeId, next);
        changed = true;
      }
    }
  }
  return depth;
}

/**
 * A card, or a lane for a wire that passes the column. The wires of one result share a lane. `order` is the
 * index of the card, or of the source of the lane, among the nodes of the effect.
 */
type LayoutItem = { id: string; card: GraphCard | null; order: number; result: string };

/**
 * By node order and not by id, because an import from the library gives new ids and must still look the same.
 */
function compareItems(a: LayoutItem, b: LayoutItem): number {
  if (a.card && !b.card) return -1;
  if (!a.card && b.card) return 1;
  return a.order - b.order || a.result.localeCompare(b.result);
}

function indexMap(layer: readonly LayoutItem[]): Map<string, number> {
  const map = new Map<string, number>();
  layer.forEach((item, i) => map.set(item.id, i));
  return map;
}

function barycenter(
  neighborIds: string[],
  neighborIndex: Map<string, number>,
  fallback: number,
): number {
  let sum = 0;
  let count = 0;
  for (const id of neighborIds) {
    const idx = neighborIndex.get(id);
    if (idx == null) continue;
    sum += idx;
    count += 1;
  }
  return count === 0 ? fallback : sum / count;
}

/** Sorts a column by the average position of the neighbours in the next one. */
function orderLayer(
  layer: LayoutItem[],
  neighborsOf: (id: string) => string[],
  neighborIndex: Map<string, number>,
): LayoutItem[] {
  const scored = layer.map((item, i) => ({
    item,
    score: barycenter(neighborsOf(item.id), neighborIndex, i),
  }));
  scored.sort((a, b) => a.score - b.score || compareItems(a.item, b.item));
  return scored.map((s) => s.item);
}

/** The rail and the Output keep their places at both ends. */
function reduceCrossings(
  layers: LayoutItem[][],
  parentsOf: Map<string, string[]>,
  childrenOf: Map<string, string[]>,
  rail: Map<string, number>,
  output: Map<string, number>,
): void {
  for (let sweep = 0; sweep < ORDER_SWEEPS; sweep += 1) {
    // By the column on the left.
    layers.forEach((layer, col) => {
      const left = layers[col - 1];
      layers[col] = orderLayer(
        layer,
        (id) => parentsOf.get(id) ?? [],
        left ? indexMap(left) : rail,
      );
    });
    // By the column on the right.
    for (const [col, layer] of [...layers.entries()].reverse()) {
      const right = layers[col + 1];
      layers[col] = orderLayer(
        layer,
        (id) => childrenOf.get(id) ?? [],
        right ? indexMap(right) : output,
      );
    }
  }
}

function placeGap(above: LayoutItem, below: LayoutItem): number {
  if (above.card && below.card) return ROW_GAP;
  if (above.card || below.card) return LANE_GAP;
  return LANE_STEP;
}

/**
 * The layout for `Tidy Nodes`, in canvas positions. Columns follow the longest path from the sources
 * (Sugiyama). Wires that pass a column get a lane of their own, so they do not run under cards.
 */
export function tidyGraph(
  nodes: readonly GraphCard[],
  edges: readonly GraphWire[],
): Record<string, Point> {
  const orderOf = new Map(nodes.map((n, i) => [n.id, i]));
  const order = (id: string) => orderOf.get(id) ?? nodes.length;
  const sortedEdges = [...edges].sort(
    (a, b) =>
      order(a.from.nodeId) - order(b.from.nodeId) ||
      order(a.into.nodeId) - order(b.into.nodeId) ||
      a.from.pin.localeCompare(b.from.pin) ||
      a.into.pin.localeCompare(b.into.pin),
  );

  const free = nodes.filter(isCanvasCard);
  const output = nodes.find((n) => isOutputCard(n));
  const rail = [
    ...nodes.filter((n) => n.category === 'place'),
    ...nodes.filter((n) => n.category === 'control'),
  ];
  const freeIds = new Set(free.map((n) => n.id));

  const depth = assignLayers(
    free,
    sortedEdges.filter((e) => freeIds.has(e.from.nodeId) && freeIds.has(e.into.nodeId)),
  );
  let maxLayer = 0;
  for (const n of free) maxLayer = Math.max(maxLayer, depth.get(n.id) ?? 0);
  const railIndex = new Map(rail.map((n, i) => [n.id, i]));
  const outputIndex = new Map(output ? [[output.id, 0]] : []);
  /** -1 for the rail, one past the last column for the Output. */
  const columnOf = (id: string): number | undefined =>
    freeIds.has(id)
      ? (depth.get(id) ?? 0)
      : railIndex.has(id)
        ? -1
        : outputIndex.has(id)
          ? maxLayer + 1
          : undefined;

  const layers = Array.from({ length: maxLayer + 1 }, (_, col) =>
    free
      .filter((n) => columnOf(n.id) === col)
      .map((n): LayoutItem => ({ id: n.id, card: n, order: order(n.id), result: '' }))
      .sort(compareItems),
  );

  const parentsOf = new Map<string, string[]>();
  const childrenOf = new Map<string, string[]>();
  const link = (from: string, to: string) => {
    const parents = parentsOf.get(to) ?? [];
    if (!parents.includes(from)) parents.push(from);
    parentsOf.set(to, parents);
    const children = childrenOf.get(from) ?? [];
    if (!children.includes(to)) children.push(to);
    childrenOf.set(from, children);
  };
  const lanes = new Set<string>();
  for (const e of sortedEdges) {
    const fromColumn = columnOf(e.from.nodeId);
    const toColumn = columnOf(e.into.nodeId);
    if (fromColumn === undefined || toColumn === undefined || toColumn <= fromColumn) continue;
    let previous = e.from.nodeId;
    for (let col = fromColumn + 1; col < toColumn; col += 1) {
      const lane = `lane:${e.from.nodeId}:${e.from.pin}:${col}`;
      if (!lanes.has(lane)) {
        lanes.add(lane);
        layers[col]?.push({
          id: lane,
          card: null,
          order: order(e.from.nodeId),
          result: e.from.pin,
        });
      }
      link(previous, lane);
      previous = lane;
    }
    link(previous, e.into.nodeId);
  }
  reduceCrossings(layers, parentsOf, childrenOf, railIndex, outputIndex);

  const out: Record<string, Point> = {};
  layers.forEach((layer, col) => {
    const x = ORIGIN_X + col * LAYOUT_COLUMN;
    let y = ORIGIN_Y;
    layer.forEach((item, index) => {
      const above = layer[index - 1];
      if (above) y += placeGap(above, item);
      if (!item.card) return;
      out[item.id] = snapGraphPos(x, y);
      y += cardHeight(item.card);
    });
  });

  return out;
}
