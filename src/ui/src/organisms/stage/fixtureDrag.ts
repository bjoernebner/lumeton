import * as THREE from 'three';
import type { StageOrthoView } from '../../lib/beamDirection';
import type { StagePoint } from '../../protocol/wireTypes';
import { movedFormation, snapToGrid, wayInStage } from './fixtureFormation';
import type { StageFixture } from './stageContent';
import type { StageDrag } from './stageDrag';
import { type StageProjection, VIEW_AXIS } from './stageProjection';

/**
 * Moves fixtures in the plane of a straight view. `carriedIds` includes the fixture that was pressed. Null when
 * the pointer does not aim at that plane.
 */
export function fixtureDrag(
  event: PointerEvent,
  fixture: StageFixture,
  carriedIds: readonly string[],
  view: StageOrthoView,
  projection: StageProjection,
): StageDrag | null {
  const at = new THREE.Vector3(fixture.x, fixture.y, fixture.z);
  const plane = new THREE.Plane().setFromNormalAndCoplanarPoint(VIEW_AXIS[view], at);
  /** Measured from the position of the fixture. */
  const grab = projection.pointOnPlane(event, plane)?.sub(at);
  if (!grab) return null;
  return {
    draftAt(event, content) {
      const held = content.fixtures.find((item) => item.id === fixture.id);
      const point = projection.pointOnPlane(event, plane)?.sub(grab);
      if (!held || !point) return null;
      const carried = content.fixtures.filter((item) => carriedIds.includes(item.id));
      // Only the two axes on the screen change. The pressed fixture is the one that snaps to the grid.
      const along = (axis: keyof StagePoint, fixed: boolean) =>
        fixed
          ? 0
          : wayInStage(
              carried,
              axis,
              snapToGrid(point[axis], event.shiftKey) - held[axis],
              content,
            );
      const by = {
        x: along('x', view === 'side'),
        y: along('y', view === 'front'),
        z: along('z', view === 'top'),
      };
      return { kind: 'fixtures', placed: movedFormation(carried, by, content) };
    },
  };
}
