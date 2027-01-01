import type { StageOrthoView } from '../../lib/beamDirection';
import type { StageBox, StagePoint } from '../../protocol/wireTypes';

/** The two stage coordinates of a straight view: across, then up. */
export const VIEW_COORDINATES: Record<
  StageOrthoView,
  readonly [keyof StagePoint, keyof StagePoint]
> = {
  top: ['x', 'y'],
  front: ['x', 'z'],
  side: ['y', 'z'],
};

/**
 * A handle in a straight view, by its place on the two coordinates of the view: -1 on the lower edge, 0 in
 * the middle, 1 on the upper edge. A corner moves two edges, the middle of a side moves one.
 */
export interface ZoneHandle {
  readonly across: -1 | 0 | 1;
  readonly up: -1 | 0 | 1;
}

/**
 * A face in the perspective: the coordinate of its normal, and whether it is the lower (-1) or the upper (1)
 * one. Its handle moves only this face.
 */
export interface ZoneFace {
  readonly coordinate: keyof StagePoint;
  readonly side: -1 | 1;
}

export type ZoneGrip =
  | { readonly kind: 'side'; readonly handle: ZoneHandle; readonly view: StageOrthoView }
  | { readonly kind: 'face'; readonly face: ZoneFace };

/** Without the middle of the box. */
export const ZONE_HANDLES: readonly ZoneHandle[] = ([-1, 0, 1] as const).flatMap((across) =>
  ([-1, 0, 1] as const).flatMap((up) => (across === 0 && up === 0 ? [] : [{ across, up }])),
);

export const ZONE_FACES: readonly ZoneFace[] = (['x', 'y', 'z'] as const).flatMap((coordinate) =>
  ([-1, 1] as const).map((side) => ({ coordinate, side })),
);

export function boxMiddle({ from, to }: StageBox): StagePoint {
  return { x: (from.x + to.x) / 2, y: (from.y + to.y) / 2, z: (from.z + to.z) / 2 };
}

/** The place of its handle. */
export function facePoint(box: StageBox, { coordinate, side }: ZoneFace): StagePoint {
  return { ...boxMiddle(box), [coordinate]: (side < 0 ? box.from : box.to)[coordinate] };
}

/** In the plane of the view through the middle of the box. */
export function handlePoint(box: StageBox, view: StageOrthoView, handle: ZoneHandle): StagePoint {
  const [across, up] = VIEW_COORDINATES[view];
  const middle = boxMiddle(box);
  const at = (coordinate: keyof StagePoint, where: -1 | 0 | 1) =>
    where === 0 ? middle[coordinate] : (where < 0 ? box.from : box.to)[coordinate];
  return { ...middle, [across]: at(across, handle.across), [up]: at(up, handle.up) };
}
