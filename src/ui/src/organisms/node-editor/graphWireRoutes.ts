/**
 * Routes the wires around the cards. A wire only runs under a card where there is no way around it. All wires
 * are routed together, so parallel ones keep a distance.
 */

import type { Box, Point } from './nodeEditorGeometry';

/** Above and below a card, in px. */
const WIRE_CLEARANCE = 10;
/** Beside a card, before a wire bends. */
const BEND_CLEARANCE = 6;
/** Cards closer than this side by side count as one band, because a wire could not bend between them. */
const BAND_MERGE_GAP = 24;
/** Bends that overlap less than this are not spread. */
const MIN_SHARED_BEND = 8;

/** How far a plain curve reaches out of its sockets. */
function curvePull(from: Point, to: Point): number {
  return Math.max(36, Math.abs(to.x - from.x) * 0.5);
}

export function wireCurve(from: Point, to: Point): string {
  const pull = curvePull(from, to);
  return `M ${from.x} ${from.y} C ${from.x + pull} ${from.y}, ${to.x - pull} ${to.y}, ${to.x} ${to.y}`;
}

/** With the cards it has to avoid. */
export type WireToRoute = {
  id: string;
  /** Wires of the same result share their path. */
  source: string;
  from: Point;
  to: Point;
  obstacles: readonly Box[];
};

/** A range of x with cards in it. */
type Band = { left: number; right: number; boxes: Box[] };

/**
 * The horizontal part of a wire through a band. `side` tells which edge of a card it follows, `room` is the
 * free space around it.
 */
type Run = {
  left: number;
  right: number;
  y: number;
  side: 'above' | 'below' | null;
  room: [number, number];
};

/** A change of height between two runs, or a run and a socket. */
type Bend = {
  wire: WireToRoute;
  x0: number;
  y0: number;
  x1: number;
  y1: number;
  /** Its center and half width, if it shares the space with other bends. */
  slot: { center: number; half: number } | null;
};

function bandsBetween(from: Point, to: Point, obstacles: readonly Box[]): Band[] {
  const inside = obstacles
    .filter((box) => box.x < to.x && box.x + box.w > from.x)
    .sort((a, b) => a.x - b.x);
  const bands: Band[] = [];
  for (const box of inside) {
    const last = bands[bands.length - 1];
    if (last && box.x <= last.right + BAND_MERGE_GAP) {
      last.right = Math.max(last.right, box.x + box.w);
      last.boxes.push(box);
    } else {
      bands.push({ left: box.x, right: box.x + box.w, boxes: [box] });
    }
  }
  return bands.map((band) => ({
    ...band,
    left: band.left - BEND_CLEARANCE,
    right: band.right + BEND_CLEARANCE,
  }));
}

/**
 * The height at which a wire crosses the band: `stay` if it is in the same opening as `wanted`, otherwise the
 * free height nearest to `wanted`.
 */
function crossing(band: Band, wanted: number, stay: number): Omit<Run, 'left' | 'right'> {
  const blocked: [number, number][] = band.boxes
    .map((box): [number, number] => [box.y - WIRE_CLEARANCE, box.y + box.h + WIRE_CLEARANCE])
    .sort((a, b) => a[0] - b[0]);
  const merged: [number, number][] = [];
  for (const [top, bottom] of blocked) {
    const last = merged[merged.length - 1];
    if (last && top <= last[1]) last[1] = Math.max(last[1], bottom);
    else merged.push([top, bottom]);
  }
  /** Null if a card is in the way. */
  const openingOf = (y: number): [number, number] | null => {
    let above = -Infinity;
    for (const [top, bottom] of merged) {
      if (y <= top) return [above, top];
      if (y < bottom) return null;
      above = bottom;
    }
    return [above, Infinity];
  };
  let free = wanted;
  let side: Run['side'] = null;
  const hit = merged.find(([top, bottom]) => wanted > top && wanted < bottom);
  if (hit) {
    side = wanted - hit[0] <= hit[1] - wanted ? 'above' : 'below';
    free = side === 'above' ? hit[0] : hit[1];
  }
  const opening = openingOf(free) ?? [free, free];
  if (stay >= opening[0] && stay <= opening[1]) return { y: stay, side: null, room: opening };
  return { y: free, side, room: opening };
}

/**
 * The runs of a wire, one per band, each near the straight line between its ends. A band that covers an end
 * leaves no room to bend, so it is crossed at the height of that end.
 */
function runsOf(wire: WireToRoute): Run[] {
  const { from, to } = wire;
  const runs: Run[] = [];
  let at = from;
  for (const band of bandsBetween(from, to, wire.obstacles)) {
    const left = Math.max(band.left, at.x);
    const right = Math.min(band.right, to.x);
    let run: Omit<Run, 'left' | 'right'>;
    if (band.left <= from.x) run = { y: from.y, side: null, room: [from.y, from.y] };
    else if (band.right >= to.x) run = { y: to.y, side: null, room: [to.y, to.y] };
    else {
      const middle = (left + right) / 2;
      const wanted = at.y + ((to.y - at.y) * (middle - at.x)) / (to.x - at.x);
      run = crossing(band, wanted, at.y);
    }
    runs.push({ left, right, ...run });
    at = { x: right, y: run.y };
  }
  return runs;
}

/**
 * Puts wires that follow the same edge `spacing` apart. The wire that ends nearest to the card stays next to
 * it, which avoids crossings.
 */
function stackRuns(routes: readonly { wire: WireToRoute; runs: Run[] }[], spacing: number): void {
  const hugging = routes.flatMap(({ wire, runs }) =>
    runs.flatMap((run) => (run.side ? [{ wire, run, side: run.side }] : [])),
  );
  const byEdge = new Map<string, typeof hugging>();
  for (const item of hugging) {
    const key = `${item.side}:${Math.round(item.run.y * 2)}`;
    byEdge.set(key, [...(byEdge.get(key) ?? []), item]);
  }
  for (const items of byEdge.values()) {
    items.sort((a, b) => a.run.left - b.run.left);
    let cluster: typeof hugging = [];
    let reach = -Infinity;
    const flush = () => {
      stackCluster(cluster, spacing);
      cluster = [];
    };
    for (const item of items) {
      if (item.run.left >= reach) flush();
      cluster.push(item);
      reach = Math.max(reach, item.run.right);
    }
    flush();
  }
}

function stackCluster(
  cluster: readonly { wire: WireToRoute; run: Run; side: 'above' | 'below' }[],
  spacing: number,
): void {
  const first = cluster[0];
  if (!first) return;
  const sources = [...new Set(cluster.map((item) => item.wire.source))];
  if (sources.length < 2) return;
  const away = first.side === 'above' ? -1 : 1;
  const endOf = (source: string) =>
    cluster.find((item) => item.wire.source === source)?.wire.to.y ?? 0;
  // Above a card the lowest end comes first, below it the highest.
  sources.sort((a, b) => away * (endOf(a) - endOf(b)) || a.localeCompare(b));
  const room = Math.min(
    ...cluster.map(({ run }) => (away < 0 ? run.y - run.room[0] : run.room[1] - run.y)),
  );
  const apart = Math.min(spacing, room / (sources.length - 1));
  for (const item of cluster) {
    item.run.y += away * apart * sources.indexOf(item.wire.source);
  }
}

/**
 * Spreads bends that share the same space. The order depends on where the wires start and whether they go up
 * or down, which avoids crossings.
 */
function fanBends(bends: Bend[], spacing: number): void {
  const turning = bends
    .filter((bend) => Math.abs(bend.y1 - bend.y0) > 0.5 && bend.x1 - bend.x0 > 0.5)
    .sort((a, b) => a.x0 - b.x0 || a.x1 - b.x1);
  let group: Bend[] = [];
  let shared: [number, number] = [0, 0];
  const flush = () => {
    fanGroup(group, shared, spacing);
    group = [];
  };
  for (const bend of turning) {
    const left = Math.max(shared[0], bend.x0);
    const right = Math.min(shared[1], bend.x1);
    if (group.length > 0 && right - left >= MIN_SHARED_BEND) {
      group.push(bend);
      shared = [left, right];
    } else {
      flush();
      group = [bend];
      shared = [bend.x0, bend.x1];
    }
  }
  flush();
}

/** Only those whose heights overlap as well. */
function fanGroup(group: readonly Bend[], shared: [number, number], spacing: number): void {
  const top = (bend: Bend) => Math.min(bend.y0, bend.y1);
  const sorted = [...group].sort((a, b) => top(a) - top(b));
  let component: Bend[] = [];
  let bottom = -Infinity;
  for (const bend of sorted) {
    if (component.length > 0 && top(bend) >= bottom) {
      fanComponent(component, shared, spacing);
      component = [];
    }
    component.push(bend);
    bottom = Math.max(bottom, bend.y0, bend.y1);
  }
  fanComponent(component, shared, spacing);
}

function fanComponent(component: readonly Bend[], shared: [number, number], spacing: number): void {
  if (component.length < 2) return;
  const down = (bend: Bend) => bend.y1 > bend.y0;
  const ordered = [...component].sort((a, b) => {
    if (down(a) !== down(b)) return down(a) ? -1 : 1;
    const sign = down(a) ? -1 : 1;
    return sign * (a.y0 - b.y0) || sign * (a.y1 - b.y1) || a.wire.id.localeCompare(b.wire.id);
  });
  const room = shared[1] - shared[0];
  const apart = Math.min(spacing, room / ordered.length);
  const half = (room - (ordered.length - 1) * apart) / 2;
  const middle = (shared[0] + shared[1]) / 2;
  ordered.forEach((bend, index) => {
    bend.slot = { center: middle + (index - (ordered.length - 1) / 2) * apart, half };
  });
}

/** With horizontal ends. */
function bendPath(bend: Bend): string {
  const { x0, y0, x1, y1, slot } = bend;
  if (y0 === y1) return ` L ${x1} ${y1}`;
  if (slot) {
    const { center, half } = slot;
    return (
      ` L ${center - half} ${y0}` +
      ` C ${center} ${y0}, ${center} ${y1}, ${center + half} ${y1}` +
      ` L ${x1} ${y1}`
    );
  }
  const pull = (x1 - x0) / 2;
  return ` C ${x0 + pull} ${y0}, ${x1 - pull} ${y1}, ${x1} ${y1}`;
}

/** The path of each wire by id. A wire that runs to the left stays a plain curve. */
export function routeWires(wires: readonly WireToRoute[], spacing: number): Map<string, string> {
  const forward = wires.filter((wire) => wire.to.x > wire.from.x);
  const routes = forward.map((wire) => ({ wire, runs: runsOf(wire) }));
  stackRuns(routes, spacing);
  const bendsOf = routes.map(({ wire, runs }) => {
    const bends: Bend[] = [];
    let at = wire.from;
    for (const run of runs) {
      bends.push({ wire, x0: at.x, y0: at.y, x1: run.left, y1: run.y, slot: null });
      at = { x: run.right, y: run.y };
    }
    bends.push({ wire, x0: at.x, y0: at.y, x1: wire.to.x, y1: wire.to.y, slot: null });
    return bends;
  });
  fanBends(bendsOf.flat(), spacing);

  const paths = new Map<string, string>();
  for (const wire of wires) {
    if (wire.to.x <= wire.from.x) paths.set(wire.id, wireCurve(wire.from, wire.to));
  }
  routes.forEach(({ wire, runs }, index) => {
    const bends = bendsOf[index] ?? [];
    const [only] = bends;
    if (runs.length === 0 && only && !only.slot) {
      paths.set(wire.id, wireCurve(wire.from, wire.to));
      return;
    }
    let path = `M ${wire.from.x} ${wire.from.y}`;
    bends.forEach((bend, at) => {
      path += bendPath(bend);
      const run = runs[at];
      if (run) path += ` L ${run.right} ${run.y}`;
    });
    paths.set(wire.id, path);
  });
  return paths;
}

/** May report too many boxes, which does no harm, but never too few. */
export function boxNearWire(box: Box, from: Point, to: Point): boolean {
  const reach = curvePull(from, to);
  return (
    box.x < Math.max(from.x, to.x) + reach &&
    box.x + box.w > Math.min(from.x, to.x) - reach &&
    box.y <= Math.max(from.y, to.y) &&
    box.y + box.h >= Math.min(from.y, to.y)
  );
}
