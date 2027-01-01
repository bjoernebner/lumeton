import * as THREE from 'three';
import type { StageOrthoView } from '../../lib/beamDirection';
import { boxCorners } from '../../lib/boxCorners';
import type { AxisBox } from '../../show/fixtureDrawing';
import type { StageView } from '../../state/uiLayout';
import type { FixtureModel, PartModel } from './stageFixtureModel';
import type { GizmoAxis, GizmoHandle, GizmoPose } from './stageGizmo';
import type { StageProjection } from './stageProjection';

/** In the perspective, and in every view around several fixtures. */
const RING_PX = 58;
/** The smallest radius of a ring in a straight view, and its distance from the box. */
const VIEW_RING_MIN_PX = 28;
const VIEW_RING_AIR_PX = 10;

/** The axis of the stage that each straight view looks along. */
const VIEW_AXIS_INDEX: Record<StageOrthoView, GizmoAxis> = { top: 2, front: 1, side: 0 };

const PERSPECTIVE_HANDLES: readonly GizmoHandle[] = [
  { kind: 'move', axis: 0 },
  { kind: 'move', axis: 1 },
  { kind: 'move', axis: 2 },
  { kind: 'turn', axis: 0 },
  { kind: 'turn', axis: 1 },
  { kind: 'turn', axis: 2 },
];

const point = new THREE.Vector3();

/**
 * Along the axes of the stage. The perspective has arrows and rings, a straight view has one ring about the
 * axis it looks along. For several fixtures the gizmo stands at the mean of their places, which does not move
 * while they turn about it.
 */
export function gizmoOnFixtures(
  models: readonly FixtureModel[],
  stage: THREE.Object3D,
  view: StageView,
  projection: StageProjection,
): GizmoPose | null {
  const [first] = models;
  if (!first) return null;
  const center = new THREE.Vector3();
  for (const { fixture } of models) center.add(point.set(fixture.x, fixture.y, fixture.z));
  stage.localToWorld(center.divideScalar(models.length));
  const pose = poseAlong(stage, center, view);
  if (models.length > 1) return pose;
  return ringedAround(pose, first.box, first.body, view, projection);
}

/** As on a fixture, but along the axes of the part's parent. */
export function gizmoOnPart(
  part: PartModel,
  box: AxisBox,
  view: StageView,
  projection: StageProjection,
): GizmoPose | null {
  const { object } = part;
  if (!object.parent) return null;
  const pose = poseAlong(object.parent, object.getWorldPosition(new THREE.Vector3()), view);
  return ringedAround(pose, box, object, view, projection);
}

function poseAlong(parent: THREE.Object3D, center: THREE.Vector3, view: StageView): GizmoPose {
  const axes = [new THREE.Vector3(), new THREE.Vector3(), new THREE.Vector3()] as const;
  parent.matrixWorld.extractBasis(...axes);
  for (const axis of axes) axis.normalize();
  const straight = view !== 'perspective';
  return {
    center,
    axes,
    handles: straight ? [{ kind: 'turn', axis: VIEW_AXIS_INDEX[view] }] : PERSPECTIVE_HANDLES,
    ringPx: RING_PX,
    axisColors: !straight,
  };
}

/**
 * Sizes the ring by the longer side of the box, not by its corners. It fits closer around a square matrix and
 * covers fewer neighbors, but the corners may stand out.
 */
function ringedAround(
  pose: GizmoPose,
  { min, max }: AxisBox,
  object: THREE.Object3D,
  view: StageView,
  projection: StageProjection,
): GizmoPose {
  if (view === 'perspective') return pose;
  const middle = projection.toScreen(pose.center);
  const reaches = boxCorners(min, max).map((corner) => {
    const at = projection.toScreen(point.copy(corner).applyMatrix4(object.matrixWorld));
    return at && middle ? Math.max(Math.abs(at.x - middle.x), Math.abs(at.y - middle.y)) : 0;
  });
  return { ...pose, ringPx: Math.max(VIEW_RING_MIN_PX, Math.max(...reaches) + VIEW_RING_AIR_PX) };
}
