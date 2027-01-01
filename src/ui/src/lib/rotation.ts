import type { AxisDegrees } from '../protocol/wireTypes';
import { toRadians, type Vector3 } from './angles';

/**
 * `v` turned about X, then Y, then Z, each counterclockwise seen from the positive axis, as in MVR, GDTF and
 * the engine.
 */
export function rotated({ x, y, z }: Vector3, degrees: AxisDegrees): Vector3 {
  const [sinX, cosX] = sinCos(degrees.x);
  const [sinY, cosY] = sinCos(degrees.y);
  const [sinZ, cosZ] = sinCos(degrees.z);
  [y, z] = [cosX * y - sinX * z, sinX * y + cosX * z];
  [x, z] = [cosY * x + sinY * z, -sinY * x + cosY * z];
  [x, y] = [cosZ * x - sinZ * y, sinZ * x + cosZ * y];
  return { x, y, z };
}

function sinCos(degrees: number): [number, number] {
  return [Math.sin(toRadians(degrees)), Math.cos(toRadians(degrees))];
}

export function sum(a: Vector3, b: Vector3): Vector3 {
  return { x: a.x + b.x, y: a.y + b.y, z: a.z + b.z };
}
