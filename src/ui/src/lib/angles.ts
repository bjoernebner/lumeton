export function toRadians(degrees: number): number {
  return (degrees * Math.PI) / 180;
}

export function toDegrees(radians: number): number {
  return (radians * 180) / Math.PI;
}

/** In the stage axes of MVR: x to the right, y upstage, z up. */
export type Vector3 = { x: number; y: number; z: number };
