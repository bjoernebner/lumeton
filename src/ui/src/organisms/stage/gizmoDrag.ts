import * as THREE from 'three';
import { toDegrees } from '../../lib/angles';
import {
  FREE_STEP_M,
  movedFormation,
  roundTo,
  snapToGrid,
  turnedAbout,
  turnedFormation,
  wayInStage,
} from './fixtureFormation';
import type { StageContent, StageFixture } from './stageContent';
import type { StageDraft, StageDrag } from './stageDrag';
import { AXIS_NAMES, type GizmoAxis, type GizmoHandle, type GizmoPose } from './stageGizmo';
import type { PartPose } from './stageInteraction';
import type { ScreenPoint, StageProjection } from './stageProjection';

/** The step of the offset fields. */
const PART_SNAP_M = 0.01;
/** Shift turns it off. */
const TURN_SNAP_DEG = 15;
/** Below this share of facing the camera, a ring counts as seen edge on. */
const EDGE_ON_FACING = 0.35;
const EDGE_ON_STEPS = 72;

/** What the gizmo moves or turns, as it was at the start of the drag. */
export interface GizmoLoad {
  moved(axis: GizmoAxis, by: number, free: boolean, content: StageContent): StageDraft;
  turned(axis: GizmoAxis, degrees: number, content: StageContent): StageDraft;
}

/** The first fixture snaps to the grid. `middle` is in stage coordinates. */
export function fixturesOnGizmo(
  fixtures: readonly [StageFixture, ...StageFixture[]],
  middle: THREE.Vector3,
): GizmoLoad {
  const [first] = fixtures;
  return {
    moved(axis, by, free, content) {
      const name = AXIS_NAMES[axis];
      const wanted = snapToGrid(first[name] + by, free) - first[name];
      const way = { x: 0, y: 0, z: 0, [name]: wayInStage(fixtures, name, wanted, content) };
      return { kind: 'fixtures', placed: movedFormation(fixtures, way, content) };
    },
    turned(axis, degrees, content) {
      return {
        kind: 'fixtures',
        placed: turnedFormation(fixtures, middle, axis, degrees, content),
      };
    },
  };
}

/** Moves and turns in the axes of the parent. */
export function partOnGizmo(partId: string, { offset, rotation }: PartPose): GizmoLoad {
  const draft = (pose: PartPose): StageDraft => ({ kind: 'part', partId, pose });
  return {
    moved(axis, by, free) {
      const name = AXIS_NAMES[axis];
      const moved = roundTo(offset[name] + by, free ? FREE_STEP_M : PART_SNAP_M);
      return draft({ offset: { ...offset, [name]: moved }, rotation });
    },
    turned(axis, degrees) {
      // Turned back to the start, it keeps exactly the angles it had.
      return draft({
        offset,
        rotation: degrees === 0 ? rotation : turnedAbout(rotation, axis, degrees),
      });
    },
  };
}

/** Null when the pointer cannot be followed from this view. */
export function gizmoDrag(
  event: PointerEvent,
  { kind, axis }: GizmoHandle,
  pose: GizmoPose,
  load: GizmoLoad,
  projection: StageProjection,
): StageDrag | null {
  if (kind === 'move') {
    const grabbed = projection.alongAxis(event, pose.center, pose.axes[axis]);
    if (grabbed === null) return null;
    return {
      draftAt(event, content) {
        const along = projection.alongAxis(event, pose.center, pose.axes[axis]);
        return along === null ? null : load.moved(axis, along - grabbed, event.shiftKey, content);
      },
    };
  }
  const turnedTo = ringTurn(projection.pixelAt(event), pose, axis, projection);
  if (!turnedTo) return null;
  return {
    draftAt(event, content) {
      const degrees = toDegrees(turnedTo(projection.pixelAt(event)));
      const snapped = event.shiftKey
        ? degrees
        : Math.round(degrees / TURN_SNAP_DEG) * TURN_SNAP_DEG;
      return load.turned(axis, snapped, content);
    },
  };
}

/** The turn in radians since the ring was grabbed. */
type RingTurn = (pointer: ScreenPoint) => number;

/**
 * A ring turns by the angle of the pointer around its center. Seen almost edge on, that angle says little, so
 * the way along the ring counts instead.
 */
function ringTurn(
  grabbed: ScreenPoint,
  pose: GizmoPose,
  axis: GizmoAxis,
  projection: StageProjection,
): RingTurn | null {
  const facing = pose.axes[axis].dot(projection.towardsViewer());
  const alongRing =
    Math.abs(facing) < EDGE_ON_FACING ? turnAlongRing(grabbed, pose, axis, projection) : null;
  return alongRing ?? turnRoundCenter(grabbed, pose, facing, projection);
}

function turnRoundCenter(
  grabbed: ScreenPoint,
  pose: GizmoPose,
  facing: number,
  projection: StageProjection,
): RingTurn | null {
  const center = projection.toScreen(pose.center);
  if (!center) return null;
  const angleOf = ({ x, y }: ScreenPoint) => Math.atan2(center.y - y, x - center.x);
  // Counterclockwise on the screen is positive when the axis of the ring points at the camera.
  const sign = facing >= 0 ? 1 : -1;
  let lastAngle = angleOf(grabbed);
  let turned = 0;
  return (pointer) => {
    const angle = angleOf(pointer);
    turned += wrapped(angle - lastAngle);
    lastAngle = angle;
    return turned * sign;
  };
}

/**
 * The turn by the way along the tangent of the ring on the screen. Null where the tangent points into the
 * view.
 */
function turnAlongRing(
  grabbed: ScreenPoint,
  pose: GizmoPose,
  axis: GizmoAxis,
  projection: StageProjection,
): RingTurn | null {
  const pixelsPerMeter = projection.pixelsPerMeterAt(pose.center);
  if (pixelsPerMeter <= 0) return null;
  const radius = pose.ringPx / pixelsPerMeter;
  const u = pose.axes[((axis + 1) % 3) as GizmoAxis];
  const v = pose.axes[((axis + 2) % 3) as GizmoAxis];
  let grabbedPlace: THREE.Vector3 | null = null;
  let nearest = Infinity;
  for (let step = 0; step < EDGE_ON_STEPS; step++) {
    const angle = (step / EDGE_ON_STEPS) * 2 * Math.PI;
    const place = pose.center
      .clone()
      .addScaledVector(u, Math.cos(angle) * radius)
      .addScaledVector(v, Math.sin(angle) * radius);
    const at = projection.toScreen(place);
    const distance = at ? Math.hypot(at.x - grabbed.x, at.y - grabbed.y) : Infinity;
    if (distance >= nearest) continue;
    nearest = distance;
    grabbedPlace = place;
  }
  if (!grabbedPlace) return null;
  const plusTurn = pose.axes[axis].clone().cross(grabbedPlace.clone().sub(pose.center));
  const from = projection.toScreen(grabbedPlace);
  const ahead = projection.toScreen(plusTurn.multiplyScalar(0.1).add(grabbedPlace));
  if (!from || !ahead) return null;
  const length = Math.hypot(ahead.x - from.x, ahead.y - from.y);
  if (length < 1e-6) return null;
  const plus = { x: (ahead.x - from.x) / length, y: (ahead.y - from.y) / length };
  return ({ x, y }) => ((x - grabbed.x) * plus.x + (y - grabbed.y) * plus.y) / pose.ringPx;
}

/** Into (-pi, pi], so a turn does not jump on the left of the center. */
function wrapped(radians: number): number {
  return Math.atan2(Math.sin(radians), Math.cos(radians));
}
