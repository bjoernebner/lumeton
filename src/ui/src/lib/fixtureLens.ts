import type { AxisLengths, FixturePart, FixtureType } from '../protocol/wireTypes';
import { rotated, sum } from './rotation';

/** A lamp is drawn as a low-poly cylinder, this wide if there is room. */
const FULL_DIAMETER_M = 0.2;
const LENGTH_RATIO = 1.25;
/** Keeps half a diameter between neighbours: (distance - D) >= D / 2. */
const NEIGHBOUR_SHARE = 2 / 3;
/** For cells on top of each other. */
const MIN_DIAMETER_M = 0.01;
/** Lamps closer than this count as one place and overlap at full size. */
const SAME_PLACE_M = 0.01;
/** The placeholder of an empty part. */
const FULL_SYMBOL_M = 0.08;
export const LENS_SIDES = 12;

/** In m. */
export interface LensSize {
  readonly diameter: number;
  readonly length: number;
  /** The width of the placeholder of an empty part. */
  readonly emptySymbol: number;
}

/** The offsets of the given parts from the fixture's center at rest; null is the type itself. */
function partOffsets(fixtureType: FixtureType, partIds: ReadonlySet<string | null>): AxisLengths[] {
  const places: AxisLengths[] = partIds.has(null) ? [{ x: 0, y: 0, z: 0 }] : [];
  const visit = (parts: readonly FixturePart[], toFixture: (at: AxisLengths) => AxisLengths) => {
    for (const part of parts) {
      if (partIds.has(part.id)) places.push(toFixture(part.offset));
      visit(part.parts, (at) => toFixture(sum(part.offset, rotated(at, part.rotation))));
    }
  };
  visit(fixtureType.parts, (at) => at);
  return places;
}

/** Infinity with fewer than two places. */
function closestGap(places: readonly AxisLengths[]): number {
  let closest = Infinity;
  places.forEach((a, index) => {
    for (const b of places.slice(index + 1)) {
      const apart = Math.hypot(a.x - b.x, a.y - b.y, a.z - b.z);
      if (apart >= SAME_PLACE_M) closest = Math.min(closest, apart);
    }
  });
  return closest;
}

function sizeBy(closest: number, full: number): number {
  return Math.max(MIN_DIAMETER_M, Math.min(full, NEIGHBOUR_SHARE * closest));
}

/**
 * One size for all lamps of a type, so a bar or a ring looks even. It shrinks until the closest pair is half
 * a diameter apart; lamps in one place do not count. The placeholders of empty parts shrink the same way.
 */
export function lensSize(
  fixtureType: FixtureType,
  lampPartIds: ReadonlySet<string | null>,
  emptyPartIds: ReadonlySet<string | null>,
): LensSize {
  const diameter = sizeBy(closestGap(partOffsets(fixtureType, lampPartIds)), FULL_DIAMETER_M);
  const emptySymbol = sizeBy(closestGap(partOffsets(fixtureType, emptyPartIds)), FULL_SYMBOL_M);
  return { diameter, length: diameter * LENGTH_RATIO, emptySymbol };
}

/** A smaller lens throws the same cone, but shorter and narrower. 1 for a full lens. */
export function beamShare(lens: LensSize): number {
  return lens.diameter / FULL_DIAMETER_M;
}
