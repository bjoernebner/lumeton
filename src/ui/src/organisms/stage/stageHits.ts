import * as THREE from 'three';
import { pickedFixture, pickedPart, type Picked } from '../../show/lampPick';
import type { FixtureModel } from './stageFixtureModel';
import type { ScreenBox, StageProjection } from './stageProjection';

/** The distance from the middle of a small fixture or part at which a press still hits it. */
const SMALL_REACH_PX = 10;

const place = new THREE.Vector3();

/** The first box the ray meets, else a small fixture close by. */
export function fixtureAt(
  models: readonly FixtureModel[],
  projection: StageProjection,
  event: MouseEvent,
): string | null {
  const [hit] = projection.aim(event).intersectObjects(
    models.map((model) => model.hit),
    false,
  );
  const model = hit && models.find((item) => item.hit === hit.object);
  if (model) return model.fixture.id;
  return smallOneAt(
    models.map((item) => ({ id: item.fixture.id, object: item.hit })),
    projection,
    event,
  );
}

/** The first part the ray meets, else a small one close by. */
export function partAt(
  model: FixtureModel,
  projection: StageProjection,
  event: MouseEvent,
): string | null {
  const hit = model.partHitBy(projection.aim(event).ray);
  return hit?.id ?? smallOneAt(model.parts, projection, event);
}

/** The one whose middle is closest to the pointer, within reach. */
function smallOneAt(
  objects: readonly { readonly id: string; readonly object: THREE.Object3D }[],
  projection: StageProjection,
  event: MouseEvent,
): string | null {
  const pointer = projection.pixelAt(event);
  let found: string | null = null;
  let nearest = SMALL_REACH_PX;
  for (const { id, object } of objects) {
    const at = projection.toScreen(object.getWorldPosition(place));
    const distance = at ? Math.hypot(at.x - pointer.x, at.y - pointer.y) : Infinity;
    if (distance > nearest) continue;
    nearest = distance;
    found = id;
  }
  return found;
}

/**
 * The lamps whose middle is inside the frame. A fixture with all its lamps inside is picked whole. One with
 * fewer than two lamps counts by its position.
 */
export function lampsInFrame(
  models: readonly FixtureModel[],
  projection: StageProjection,
  frame: ScreenBox,
): Picked[] {
  const holds = (object: THREE.Object3D) => {
    const at = projection.toScreen(object.getWorldPosition(place));
    return (
      at !== null &&
      at.x >= frame.left &&
      at.x <= frame.right &&
      at.y >= frame.top &&
      at.y <= frame.bottom
    );
  };
  return models.flatMap(({ fixture, lamps, body }): Picked[] => {
    const whole = [pickedFixture(fixture.id)];
    if (lamps.length === 0) return holds(body) ? whole : [];
    const inside = lamps.filter((lamp) => holds(lamp.object));
    if (inside.length === lamps.length) return whole;
    return inside.map((lamp) => pickedPart(fixture.id, lamp.id));
  });
}
