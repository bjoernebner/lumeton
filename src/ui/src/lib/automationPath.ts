import type { AutomationKey } from '../protocol/wireTypes';

type Point = { x: number; y: number };

/** Room above and below a curve on a clip, so a key at the end of its range is not cut off. */
export const CURVE_PAD_PX = 4;

/** The y of a share of the scale, with `pad` pixels of room at both ends. */
export function curveShareY(share: number, height: number, pad: number): number {
  return pad + (1 - share) * (height - pad * 2);
}

/** The inverse of `curveShareY`. */
export function curveYShare(y: number, height: number, pad: number): number {
  return 1 - (y - pad) / (height - pad * 2);
}

/** The Curve segment as the engine plays it. */
function smoothstep(t: number): number {
  return t * t * (3 - 2 * t);
}

/** Points per Curve segment. */
const CURVE_STEPS = 8;
/** Points per segment on a `CurveScale`, where even a linear segment bends. */
const BENT_STEPS = 16;

/**
 * A scale on which the engine's way between two keys is no straight line. Milliseconds are drawn on a log
 * scale. A hue has a `circle` and takes the shorter way around, so it may leave the lane at one edge and come
 * back at the other.
 */
export type CurveScale = { valueY: (value: number) => number; circle?: number };

/** The end of the shorter way from `from`, which may lie past an edge. */
function shorterWayEnd(from: number, to: number, circle: number): number {
  const delta = to - from;
  if (delta > circle / 2) return to - circle;
  if (delta < -circle / 2) return to + circle;
  return to;
}

/**
 * The SVG path of a curve as the engine plays it, with the first and last values held to the edges at 0 and
 * `width`. `points` are the keys in pixels, some maybe beyond an edge; two on one beat make a jump. Null
 * without keys.
 */
export function automationPath(
  keys: readonly AutomationKey<number>[],
  points: readonly Point[],
  width: number,
  scale?: CurveScale,
): string | null {
  const first = points[0];
  const last = points[points.length - 1];
  if (!first || !last) return null;
  const parts: string[] = [`M ${Math.min(0, first.x).toFixed(1)} ${first.y.toFixed(1)}`];
  if (first.x > 0) parts.push(`L ${first.x.toFixed(1)} ${first.y.toFixed(1)}`);
  for (let i = 0; i + 1 < points.length; i++) {
    const pa = points[i]!;
    const pb = points[i + 1]!;
    const segment = keys[i]?.outSegment;
    const va = keys[i]?.value;
    const vb = keys[i + 1]?.value;
    if (scale && pa.x < pb.x && segment !== 'hold' && va !== undefined && vb !== undefined) {
      const { valueY, circle } = scale;
      const end = circle === undefined ? vb : shorterWayEnd(va, vb, circle);
      // Past an edge the hue goes on from the other one.
      const turn = circle === undefined ? 0 : end < 0 ? circle : end > circle ? -circle : 0;
      const edge = turn > 0 ? 0 : (circle ?? 0);
      const leave = (x: number) => {
        parts.push(`L ${x.toFixed(1)} ${valueY(edge).toFixed(1)}`);
        parts.push(`M ${x.toFixed(1)} ${valueY(edge + turn).toFixed(1)}`);
      };
      if (turn !== 0 && va === edge) leave(pa.x);
      let before = va;
      for (let s = 1; s <= BENT_STEPS; s++) {
        const t = s / BENT_STEPS;
        const u = segment === 'curve' ? smoothstep(t) : t;
        const value = va + u * (end - va);
        const x = pa.x + t * (pb.x - pa.x);
        const past = turn !== 0 && (value - edge) * turn <= 0;
        if (past && (before - edge) * turn > 0) {
          const stepWidth = (pb.x - pa.x) / BENT_STEPS;
          leave(x - stepWidth + (stepWidth * (edge - before)) / (value - before));
        }
        parts.push(`L ${x.toFixed(1)} ${valueY(past ? value + turn : value).toFixed(1)}`);
        before = value;
      }
      // A way that ends on an edge meets its key on the other one.
      if (end + turn !== vb) parts.push(`M ${pb.x.toFixed(1)} ${pb.y.toFixed(1)}`);
    } else if (segment === 'hold') {
      parts.push(`L ${pb.x.toFixed(1)} ${pa.y.toFixed(1)}`);
      parts.push(`L ${pb.x.toFixed(1)} ${pb.y.toFixed(1)}`);
    } else if (segment === 'curve') {
      for (let s = 1; s <= CURVE_STEPS; s++) {
        const t = s / CURVE_STEPS;
        const u = smoothstep(t);
        parts.push(
          `L ${(pa.x + t * (pb.x - pa.x)).toFixed(1)} ${(pa.y + u * (pb.y - pa.y)).toFixed(1)}`,
        );
      }
    } else {
      parts.push(`L ${pb.x.toFixed(1)} ${pb.y.toFixed(1)}`);
    }
  }
  if (last.x < width) parts.push(`L ${width.toFixed(1)} ${last.y.toFixed(1)}`);
  return parts.join(' ');
}
