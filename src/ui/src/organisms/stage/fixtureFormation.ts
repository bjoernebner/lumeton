import * as THREE from 'three';
import { toDegrees, toRadians } from '../../lib/angles';
import { clamp } from '../../lib/clamp';
import type { AxisDegrees, StagePoint } from '../../protocol/wireTypes';
import { heldInStage, stageReach } from '../../show/stageBounds';
import type { StageFixture } from './stageContent';
import type { GizmoAxis } from './stageGizmo';
import type { FixturePose, PlacedFixture } from './stageInteraction';
import type { StageSides } from './stageRoom';

/** Shift turns it off. */
const SNAP_M = 0.25;
export const FREE_STEP_M = 0.001;
/** The step in which a turn goes back until every fixture fits on the stage. */
const TURN_BACK_DEG = 1;

export function snapToGrid(meters: number, free: boolean): number {
  return free ? meters : roundTo(meters, SNAP_M);
}

/** Avoids a negative zero. */
export function roundTo(value: number, step: number): number {
  return Math.round(value / step) * step + 0;
}

export function samePose(a: FixturePose, b: FixturePose): boolean {
  return (
    a.x === b.x &&
    a.y === b.y &&
    a.z === b.z &&
    a.rotationXDeg === b.rotationXDeg &&
    a.rotationYDeg === b.rotationYDeg &&
    a.rotationZDeg === b.rotationZDeg
  );
}

/** How far the fixtures can move together along an axis before the first one meets the edge of the stage. */
export function wayInStage(
  fixtures: readonly StageFixture[],
  axis: keyof StagePoint,
  by: number,
  stage: StageSides,
): number {
  const reach = stageReach(stage)[axis];
  const least = Math.max(...fixtures.map((fixture) => reach.min - fixture[axis]));
  const most = Math.min(...fixtures.map((fixture) => reach.max - fixture[axis]));
  return clamp(by, least, most);
}

/** Rounded to the millimeter and kept inside the stage. */
export function movedFormation(
  fixtures: readonly StageFixture[],
  by: StagePoint,
  stage: StageSides,
): PlacedFixture[] {
  return fixtures.map((fixture) => {
    const moved = (axis: keyof StagePoint) =>
      by[axis] === 0 ? fixture[axis] : roundTo(fixture[axis] + by[axis], FREE_STEP_M);
    const { rotationXDeg, rotationYDeg, rotationZDeg } = fixture;
    const place = heldInStage({ x: moved('x'), y: moved('y'), z: moved('z') }, stage);
    return { fixtureId: fixture.id, pose: { ...place, rotationXDeg, rotationYDeg, rotationZDeg } };
  });
}

/**
 * Turns the fixtures together about an axis of the stage through `middle`. If one of them would leave the
 * stage, all stop at the last angle that holds every one, even off the snap.
 */
export function turnedFormation(
  fixtures: readonly StageFixture[],
  middle: THREE.Vector3,
  axis: GizmoAxis,
  degrees: number,
  stage: StageSides,
): PlacedFixture[] {
  let angle = degrees;
  let turned = turnedInStage(fixtures, middle, axis, angle, stage);
  while (!turned) {
    angle = Math.sign(angle) * Math.max(0, Math.abs(angle) - TURN_BACK_DEG);
    turned = turnedInStage(fixtures, middle, axis, angle, stage);
  }
  return turned;
}

/** Null when a fixture would leave the stage. */
function turnedInStage(
  fixtures: readonly StageFixture[],
  middle: THREE.Vector3,
  axis: GizmoAxis,
  degrees: number,
  stage: StageSides,
): PlacedFixture[] | null {
  // Turned back to the start, it keeps exactly the angles it had.
  if (degrees === 0) return movedFormation(fixtures, { x: 0, y: 0, z: 0 }, stage);
  const turned: PlacedFixture[] = [];
  for (const fixture of fixtures) {
    const place = turnedPlace(fixture, middle, axis, degrees);
    const held = heldInStage(place, stage);
    const outside = Math.hypot(place.x - held.x, place.y - held.y, place.z - held.z);
    if (outside > FREE_STEP_M) return null;
    const { rotationXDeg: x, rotationYDeg: y, rotationZDeg: z } = fixture;
    const rotation = turnedAbout({ x, y, z }, axis, degrees);
    turned.push({
      fixtureId: fixture.id,
      pose: {
        ...held,
        rotationXDeg: rotation.x,
        rotationYDeg: rotation.y,
        rotationZDeg: rotation.z,
      },
    });
  }
  return turned;
}

const AXIS_VECTORS: readonly [THREE.Vector3, THREE.Vector3, THREE.Vector3] = [
  new THREE.Vector3(1, 0, 0),
  new THREE.Vector3(0, 1, 0),
  new THREE.Vector3(0, 0, 1),
];

/**
 * Turns a rotation about an axis of its parent. The model counts X, then Y, then Z about the parent's axes
 * (`turn` in `stageFixtureModel.ts`). The new turn comes last, so the body turns as a whole.
 */
export function turnedAbout(degrees: AxisDegrees, axis: GizmoAxis, angleDeg: number): AxisDegrees {
  const euler = new THREE.Euler(
    toRadians(degrees.x),
    toRadians(degrees.y),
    toRadians(degrees.z),
    'ZYX',
  );
  const turned = new THREE.Quaternion().setFromEuler(euler);
  const turn = new THREE.Quaternion().setFromAxisAngle(AXIS_VECTORS[axis], toRadians(angleDeg));
  turned.premultiply(turn);
  euler.setFromQuaternion(turned, 'ZYX');
  return { x: tidyDegrees(euler.x), y: tidyDegrees(euler.y), z: tidyDegrees(euler.z) };
}

/** About an axis of the parent through `middle`, rounded to the millimeter. */
function turnedPlace(
  { x, y, z }: StagePoint,
  middle: THREE.Vector3,
  axis: GizmoAxis,
  angleDeg: number,
): StagePoint {
  const place = new THREE.Vector3(x, y, z)
    .sub(middle)
    .applyAxisAngle(AXIS_VECTORS[axis], toRadians(angleDeg))
    .add(middle);
  const tidy = (meters: number) => Math.round(meters * 1000) / 1000 + 0;
  return { x: tidy(place.x), y: tidy(place.y), z: tidy(place.z) };
}

/** Degrees in (-180, 180] to a hundredth, without a negative zero. */
function tidyDegrees(radians: number): number {
  const degrees = Math.round(toDegrees(radians) * 100) / 100 + 0;
  return degrees <= -180 ? degrees + 360 : degrees;
}
