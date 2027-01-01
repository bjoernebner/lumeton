import * as THREE from 'three';
import { distanceToSegment, type ScreenPoint, type StageProjection } from './stageProjection';

const SVG = 'http://www.w3.org/2000/svg';
/** From the center to the tip, in the perspective. */
const ARROW_PX = 84;
const ARROW_HEAD_PX = 10;
const ARROW_HEAD_HALF_PX = 4;
/** An arrow shorter than this share of its length points into the view and is hidden. */
const MIN_ARROW_SHARE = 0.2;
const RING_STEPS = 64;
/** The largest distance between a press and the line of a handle. */
const HANDLE_REACH_PX = 7;

/** x, y or z of the stage, or of the parent of a part. */
export type GizmoAxis = 0 | 1 | 2;

export const AXIS_NAMES = ['x', 'y', 'z'] as const;

/** An arrow moves along one axis, a ring turns about one. */
export interface GizmoHandle {
  readonly kind: 'move' | 'turn';
  readonly axis: GizmoAxis;
}

/** In world space. */
export interface GizmoPose {
  readonly center: THREE.Vector3;
  /** Unit vectors in world space: the axes of the stage, or of the parent of a part. */
  readonly axes: readonly [THREE.Vector3, THREE.Vector3, THREE.Vector3];
  readonly handles: readonly GizmoHandle[];
  readonly ringPx: number;
  /** False draws the handles in the Ink of the selection. */
  readonly axisColors: boolean;
}

interface DrawnHandle {
  readonly handle: GizmoHandle;
  readonly points: readonly ScreenPoint[];
}

const tip = new THREE.Vector3();
const around = new THREE.Vector3();

/** The largest distance from the center on the screen. */
export function gizmoReachPx(pose: GizmoPose): number {
  return Math.max(
    ...pose.handles.map((handle) => (handle.kind === 'move' ? ARROW_PX : pose.ringPx)),
  );
}

export function sameHandle(a: GizmoHandle | null, b: GizmoHandle | null): boolean {
  return a === b || (a !== null && b !== null && a.kind === b.kind && a.axis === b.axis);
}

/** Drawn over the stage in screen space, so the handles keep their size and nothing covers them. */
export class StageGizmo {
  private readonly svg = document.createElementNS(SVG, 'svg');
  private drawn: DrawnHandle[] = [];

  constructor(host: HTMLElement) {
    this.svg.setAttribute('class', 'stage3d-gizmo');
    host.append(this.svg);
  }

  /** `hot` is the handle under the pointer or held. While one is held, only that one shows. */
  draw(
    pose: GizmoPose | null,
    projection: StageProjection,
    hot: GizmoHandle | null,
    held: boolean,
  ) {
    this.drawn = [];
    const shapes: SVGElement[] = [];
    const center = pose && projection.toScreen(pose.center);
    const pixelsPerMeter = pose ? projection.pixelsPerMeterAt(pose.center) : 0;
    if (pose && center && pixelsPerMeter > 0) {
      for (const handle of pose.handles) {
        if (held && !sameHandle(handle, hot)) continue;
        const points =
          handle.kind === 'move'
            ? this.arrowPoints(pose, handle.axis, center, projection, pixelsPerMeter)
            : this.ringPoints(pose, handle.axis, projection, pixelsPerMeter);
        if (!points) continue;
        this.drawn.push({ handle, points });
        const color = pose.axisColors ? `is-${AXIS_NAMES[handle.axis]}` : 'is-selection';
        const state = sameHandle(handle, hot) ? ' is-hot' : '';
        const line = document.createElementNS(SVG, handle.kind === 'move' ? 'polyline' : 'polygon');
        line.setAttribute('class', `stage3d-gizmo-line ${color}${state}`);
        line.setAttribute('points', pointList(points));
        shapes.push(line);
        if (handle.kind === 'move') shapes.push(arrowHead(points, `${color}${state}`));
      }
    }
    this.svg.replaceChildren(...shapes);
  }

  private arrowPoints(
    pose: GizmoPose,
    axis: GizmoAxis,
    center: ScreenPoint,
    projection: StageProjection,
    pixelsPerMeter: number,
  ): readonly ScreenPoint[] | null {
    tip
      .copy(pose.axes[axis])
      .multiplyScalar(ARROW_PX / pixelsPerMeter)
      .add(pose.center);
    const end = projection.toScreen(tip);
    if (!end) return null;
    const length = Math.hypot(end.x - center.x, end.y - center.y);
    return length < ARROW_PX * MIN_ARROW_SHARE ? null : [center, end];
  }

  private ringPoints(
    pose: GizmoPose,
    axis: GizmoAxis,
    projection: StageProjection,
    pixelsPerMeter: number,
  ): readonly ScreenPoint[] | null {
    const radius = pose.ringPx / pixelsPerMeter;
    const u = pose.axes[((axis + 1) % 3) as GizmoAxis];
    const v = pose.axes[((axis + 2) % 3) as GizmoAxis];
    const points: ScreenPoint[] = [];
    for (let step = 0; step < RING_STEPS; step++) {
      const angle = (step / RING_STEPS) * 2 * Math.PI;
      around
        .copy(pose.center)
        .addScaledVector(u, Math.cos(angle) * radius)
        .addScaledVector(v, Math.sin(angle) * radius);
      const at = projection.toScreen(around);
      if (!at) return null;
      points.push(at);
    }
    return points;
  }

  /** The closest one within reach. */
  handleAt(pointer: ScreenPoint): GizmoHandle | null {
    let found: GizmoHandle | null = null;
    let nearest = HANDLE_REACH_PX;
    for (const { handle, points } of this.drawn) {
      const closed = handle.kind === 'turn';
      const distance = distanceToLine(pointer, points, closed);
      if (distance > nearest) continue;
      nearest = distance;
      found = handle;
    }
    return found;
  }

  dispose() {
    this.svg.remove();
  }
}

function pointList(points: readonly ScreenPoint[]): string {
  return points.map(({ x, y }) => `${x.toFixed(1)},${y.toFixed(1)}`).join(' ');
}

/** In screen space, so it keeps its size. */
function arrowHead(points: readonly ScreenPoint[], classes: string): SVGElement {
  const [from, to] = [points[0], points[points.length - 1]];
  const head = document.createElementNS(SVG, 'polygon');
  head.setAttribute('class', `stage3d-gizmo-head ${classes}`);
  if (!from || !to) return head;
  const length = Math.hypot(to.x - from.x, to.y - from.y) || 1;
  const along = { x: (to.x - from.x) / length, y: (to.y - from.y) / length };
  const base = { x: to.x - along.x * ARROW_HEAD_PX, y: to.y - along.y * ARROW_HEAD_PX };
  const side = { x: -along.y * ARROW_HEAD_HALF_PX, y: along.x * ARROW_HEAD_HALF_PX };
  head.setAttribute(
    'points',
    pointList([
      to,
      { x: base.x + side.x, y: base.y + side.y },
      { x: base.x - side.x, y: base.y - side.y },
    ]),
  );
  return head;
}

function distanceToLine(point: ScreenPoint, line: readonly ScreenPoint[], closed: boolean): number {
  let nearest = Infinity;
  const count = closed ? line.length : line.length - 1;
  for (let i = 0; i < count; i++) {
    const a = line[i];
    const b = line[(i + 1) % line.length];
    if (a && b) nearest = Math.min(nearest, distanceToSegment(point, a, b));
  }
  return nearest;
}
