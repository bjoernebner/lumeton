import type { FixtureType, MotionAxis } from '../protocol/wireTypes';
import { toDegrees, type Vector3 } from '../lib/angles';
import type { FixtureOrientation } from '../lib/beamDirection';

/** The angles at 0 % and at 100 %. */
export interface AxisTravel {
  fromDeg: number;
  toDeg: number;
}

/** In the stage axes of MVR; left and right as the audience sees it. */
export type BeamWay = 'down' | 'up' | 'toAudience' | 'away' | 'left' | 'right';

const WAY_VECTORS: Record<BeamWay, Vector3> = {
  down: { x: 0, y: 0, z: -1 },
  up: { x: 0, y: 0, z: 1 },
  toAudience: { x: 0, y: -1, z: 0 },
  away: { x: 0, y: 1, z: 0 },
  left: { x: -1, y: 0, z: 0 },
  right: { x: 1, y: 0, z: 0 },
};

export const BEAM_WAY_LABELS: Record<BeamWay, string> = {
  down: 'down',
  up: 'up',
  toAudience: 'audience',
  away: 'upstage',
  left: 'left',
  right: 'right',
};

export const BEAM_WAYS: readonly BeamWay[] = ['down', 'up', 'left', 'right', 'away', 'toAudience'];

/** At a right angle to `way`. */
export function waysAcross(way: BeamWay): BeamWay[] {
  const v = WAY_VECTORS[way];
  return BEAM_WAYS.filter((other) => {
    const o = WAY_VECTORS[other];
    return v.x * o.x + v.y * o.y + v.z * o.z === 0;
  });
}

/** A right angle, so the answer is always one of the six directions. */
const TEST_DEG = 90;

/** A smaller move would be hard to see. */
const MIN_TEST_DEG = 30;

/** Up to 90 degrees in the plus direction, or in the minus direction if there is more room. */
export function testDegrees(travel: AxisTravel): number {
  const plus = Math.max(travel.fromDeg, travel.toDeg);
  const minus = -Math.min(travel.fromDeg, travel.toDeg);
  return plus >= MIN_TEST_DEG || plus >= minus
    ? Math.min(TEST_DEG, plus)
    : -Math.min(TEST_DEG, minus);
}

function cross(a: Vector3, b: Vector3): Vector3 {
  return { x: a.y * b.z - a.z * b.y, y: a.z * b.x - a.x * b.z, z: a.x * b.y - a.y * b.x };
}

/** In (-180, 180], without -0. */
function tidyDegrees(radians: number): number {
  const degrees = Math.round(toDegrees(radians) * 1e6) / 1e6 + 0;
  return degrees === -180 ? 180 : degrees;
}

/**
 * The rotation of a fixture (X, then Y, then Z, as in MVR) from two answers: where it beams at home, and
 * where after a tilt in the direction `tiltSign`. Unrotated it beams down, and a plus tilt leans the beam
 * upstage.
 */
export function mountingFor(home: BeamWay, tilted: BeamWay, tiltSign: number): FixtureOrientation {
  const bodyZ = WAY_VECTORS[home];
  const bodyZUp = { x: -bodyZ.x, y: -bodyZ.y, z: -bodyZ.z };
  const tilt = WAY_VECTORS[tilted];
  const bodyY = { x: tilt.x * tiltSign, y: tilt.y * tiltSign, z: tilt.z * tiltSign };
  const bodyX = cross(bodyY, bodyZUp);
  // The columns of the rotation Rz · Ry · Rx are the axes of the body.
  const sinY = -bodyX.z;
  if (Math.abs(sinY) < 1 - 1e-9) {
    return {
      rotationXDeg: tidyDegrees(Math.atan2(bodyY.z, bodyZUp.z)),
      rotationYDeg: tidyDegrees(Math.asin(sinY)),
      rotationZDeg: tidyDegrees(Math.atan2(bodyX.y, bodyX.x)),
    };
  }
  // At a right angle about Y, X and Z turn about the same axis, so X stays 0.
  return {
    rotationXDeg: 0,
    rotationYDeg: tidyDegrees(Math.asin(Math.sign(sinY))),
    rotationZDeg: tidyDegrees(Math.atan2(-bodyY.x, bodyY.y)),
  };
}

function travelOf(axis: MotionAxis | undefined): AxisTravel | null {
  if (axis?.fromDeg === undefined || axis.toDeg === undefined) return null;
  return { fromDeg: axis.fromDeg, toDeg: axis.toDeg };
}

/** Of the first Motion. Null unless both axes have a known travel. */
export function motionOf(fixtureType: FixtureType): { pan: AxisTravel; tilt: AxisTravel } | null {
  for (const capability of fixtureType.capabilities) {
    if (capability.kind !== 'motion') continue;
    const pan = travelOf(capability.pan);
    const tilt = travelOf(capability.tilt);
    return pan && tilt ? { pan, tilt } : null;
  }
  return null;
}
