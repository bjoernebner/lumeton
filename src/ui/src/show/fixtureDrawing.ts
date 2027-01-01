import type {
  AxisDegrees,
  AxisLengths,
  FixturePart,
  FixtureType,
  GoboImage,
  GoboPreview,
  SourceFileState,
} from '../protocol/wireTypes';
import { fixtureLights } from './fixtureDisplay';
import { mixedOf } from './fixtureParts';
import { rotated, sum } from '../lib/rotation';
import { type LensSize, lensSize } from '../lib/fixtureLens';

/** Room between a box and its content. */
const FIXTURE_AIR_M = 0.03;
const PART_AIR_M = 0.01;

export interface AxisBox {
  readonly min: AxisLengths;
  readonly max: AxisLengths;
}

/** A node of the part tree as the stage draws it. Lenses and placeholder sit at its center. */
export interface DrawnPart {
  /** Null for the type itself. */
  readonly partId: string | null;
  readonly name: string;
  /** The index among siblings of the same name, from 1; null when the name is unique. */
  readonly sameNameIndex: number | null;
  readonly offset: AxisLengths;
  readonly rotation: AxisDegrees;
  /** As the live preview counts them. */
  readonly lights: readonly number[];
  /** Without Dim, Color and Motion, drawn as a placeholder. */
  readonly empty: boolean;
  /** Pan and tilt of the live preview turn this node, the first one with a Motion. */
  readonly moves: boolean;
  readonly parts: readonly DrawnPart[];
}

/** Lenses, beams and one box, without a housing. */
export interface FixtureDrawing {
  readonly root: DrawnPart;
  /** In the fixture's own axes with the head at home. A turned part may stick out of it. */
  readonly box: AxisBox;
  readonly lens: LensSize;
  /** The type has neither Dim nor Color, like a hazer. The stage draws a small symbol instead. */
  readonly lampless: boolean;
  /** The innermost first. */
  readonly motionRotations: readonly AxisDegrees[];
  /** By capability and place. A gobo without a picture shows its number. */
  readonly goboImages: ReadonlyMap<string, GoboImage>;
}

function goboKey(capabilityId: string, place: number): string {
  return `${capabilityId}/${place}`;
}

/** Undefined for a gobo without a picture. */
export function goboImageOf(
  drawing: FixtureDrawing,
  gobo: GoboPreview | undefined,
): GoboImage | undefined {
  return gobo && drawing.goboImages.get(goboKey(gobo.capabilityId, gobo.place));
}

/** The place counts the settings with an image from 1, as the engine does. */
function goboImagesOf(fixtureType: FixtureType, pictures: GoboPictures): Map<string, GoboImage> {
  const images = new Map<string, GoboImage>();
  for (const capability of fixtureType.capabilities) {
    if (capability.kind !== 'gobo') continue;
    const pictured = capability.settings.flatMap(({ image }) => (image === undefined ? [] : image));
    pictured.forEach((name, index) => {
      const image = pictures[name];
      if (image) images.set(goboKey(capability.id, index + 1), image);
    });
  }
  return images;
}

/** By the name in the gobo setting. */
export type GoboPictures = Readonly<Partial<Record<string, GoboImage>>>;

/** For an imported type whose file is not on this computer. */
const NO_GOBO_PICTURES: GoboPictures = {};

/** An imported type has its pictures in its file, any other in the factory library. */
export function goboPicturesOf(
  fixtureType: FixtureType,
  sourceFiles: readonly SourceFileState[],
  factoryGobos: GoboPictures,
): GoboPictures {
  const hash = fixtureType.source?.fileHash;
  if (hash === undefined) return factoryGobos;
  return sourceFiles.find((file) => file.fileHash === hash)?.goboImages ?? NO_GOBO_PICTURES;
}

const ZERO = { x: 0, y: 0, z: 0 };

/** A part without Dim, Color or Motion gets only a placeholder. */
export function fixtureDrawing(fixtureType: FixtureType, pictures: GoboPictures): FixtureDrawing {
  const mixed = mixedOf(fixtureType);
  const filledParts = new Set(mixed.map((capability) => capability.partId ?? null));
  const isEmptyPart = (part: FixturePart) => !filledParts.has(part.id);
  const movingParts = new Set(
    mixed
      .filter((capability) => capability.kind === 'motion')
      .map((capability) => capability.partId ?? null),
  );
  const lights = fixtureLights(fixtureType);
  const emptyParts = new Set<string>();
  const visitParts = (parts: readonly FixturePart[]) => {
    for (const part of parts) {
      if (isEmptyPart(part)) emptyParts.add(part.id);
      visitParts(part.parts);
    }
  };
  visitParts(fixtureType.parts);
  const lens = lensSize(fixtureType, new Set(lights.map((light) => light.partId)), emptyParts);
  const lightsByPart = new Map<string | null, number[]>();
  lights.forEach((light, index) => {
    const indices = lightsByPart.get(light.partId) ?? [];
    indices.push(index);
    lightsByPart.set(light.partId, indices);
  });
  let motionRotations: readonly AxisDegrees[] | null = null;

  const build = (
    node: Pick<FixturePart, 'name' | 'offset' | 'rotation' | 'parts'>,
    partId: string | null,
    sameNameIndex: number | null,
    empty: boolean,
    rotations: readonly AxisDegrees[],
  ): DrawnPart => {
    // In tree order, as the engine picks the motion of the preview.
    const moves = motionRotations === null && movingParts.has(partId);
    if (moves) motionRotations = rotations;
    return {
      partId,
      name: node.name,
      sameNameIndex,
      offset: node.offset,
      rotation: node.rotation,
      lights: lightsByPart.get(partId) ?? [],
      empty,
      moves,
      parts: node.parts.map((part) =>
        build(part, part.id, sameNameIndexOf(node.parts, part), isEmptyPart(part), [
          part.rotation,
          ...rotations,
        ]),
      ),
    };
  };

  const root = build({ ...fixtureType, offset: ZERO, rotation: ZERO }, null, null, false, []);
  const lampless = lightsByPart.size === 0;
  // Without a lamp the box is as large as one, for the pointer and the gizmo.
  const box = restBox(lampless ? { ...root, lights: [0] } : root, lens);
  return {
    root,
    box,
    lens,
    lampless,
    motionRotations: motionRotations ?? [],
    goboImages: goboImagesOf(fixtureType, pictures),
  };
}

/** At rest, in the axes of the node. */
export function restBox(node: DrawnPart, lens: LensSize): AxisBox {
  const air = node.partId === null ? FIXTURE_AIR_M : PART_AIR_M;
  const min = { x: Infinity, y: Infinity, z: Infinity };
  const max = { x: -Infinity, y: -Infinity, z: -Infinity };
  const hold = (center: AxisLengths, half: AxisLengths) => {
    for (const axis of ['x', 'y', 'z'] as const) {
      min[axis] = Math.min(min[axis], center[axis] - half[axis] - air);
      max[axis] = Math.max(max[axis], center[axis] + half[axis] + air);
    }
  };
  /** `toBox` converts a point of the node into the axes of the box. */
  const visit = (inner: DrawnPart, toBox: (point: AxisLengths) => AxisLengths) => {
    const center = toBox(ZERO);
    if (inner.lights.length > 0) {
      const tip = toBox({ x: 0, y: 0, z: 1 });
      // How far a cylinder reaches along an axis of the box.
      const reach = (along: number) =>
        (Math.abs(along) * lens.length +
          Math.sqrt(Math.max(0, 1 - along * along)) * lens.diameter) /
        2;
      hold(center, {
        x: reach(tip.x - center.x),
        y: reach(tip.y - center.y),
        z: reach(tip.z - center.z),
      });
    } else {
      const half = inner.empty ? lens.emptySymbol / 2 : 0;
      hold(center, { x: half, y: half, z: half });
    }
    for (const part of inner.parts) {
      visit(part, (point) => toBox(sum(part.offset, rotated(point, part.rotation))));
    }
  };
  visit(node, (point) => point);
  return { min, max };
}

/** From 1; null when the name is unique. */
function sameNameIndexOf(siblings: readonly FixturePart[], part: FixturePart): number | null {
  const sameName = siblings.filter((sibling) => sibling.name === part.name);
  return sameName.length > 1 ? sameName.indexOf(part) + 1 : null;
}
