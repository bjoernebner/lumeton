import type { Mask, StageBox, StagePoint, ZoneAxis } from '../protocol/wireTypes';

export const ZONE_AXIS_COORDINATE: Record<ZoneAxis, keyof StagePoint> = {
  width: 'x',
  depth: 'y',
  height: 'z',
};

/**
 * 0 at the start of the axis, 1 at its end, the middle if the box is flat. Must match `StageBox::share` in
 * the engine.
 */
function shareOfBox(box: StageBox, point: StagePoint, axis: ZoneAxis): number {
  const coordinate = ZONE_AXIS_COORDINATE[axis];
  const length = box.to[coordinate] - box.from[coordinate];
  if (length <= 0) return 0.5;
  return (point[coordinate] - box.from[coordinate]) / length;
}

/** Must match `Mask::factor` in the engine. */
export function maskFactorAt(mask: Pick<Mask, 'shape' | 'reverse'>, share: number): number {
  const falloff = mask.shape === 'linear' ? share : 1 - Math.abs(2 * share - 1);
  return mask.reverse ? 1 - falloff : falloff;
}

export function maskFactor(mask: Mask, box: StageBox, point: StagePoint): number {
  return maskFactorAt(mask, shareOfBox(box, point, mask.axis));
}
