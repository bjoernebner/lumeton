import * as THREE from 'three';
import { clamp } from '../../lib/clamp';
import type { StageBox, StagePoint } from '../../protocol/wireTypes';
import { stageReach } from '../../show/stageBounds';
import { snapToGrid } from './fixtureFormation';
import type { StageDrag } from './stageDrag';
import { type StageProjection, VIEW_AXIS } from './stageProjection';
import { facePoint, VIEW_COORDINATES, type ZoneFace, type ZoneGrip } from './zoneBoxGeometry';

/**
 * The held edges snap to the grid of the fixtures; Shift turns it off. An edge stops at the edge of the stage and
 * at the opposite edge, so the box can get flat but never turns inside out.
 */
export function zoneBoxDrag(
  grip: ZoneGrip,
  zoneId: string,
  box: StageBox,
  projection: StageProjection,
): StageDrag {
  return {
    draftAt(event, content) {
      const plane =
        grip.kind === 'side'
          ? new THREE.Plane(VIEW_AXIS[grip.view], 0)
          : facePlane(box, grip.face, projection.eye());
      const point = projection.pointOnPlane(event, plane);
      if (!point) return null;
      const reach = stageReach(content);
      const from = { ...box.from };
      const to = { ...box.to };
      const move = (coordinate: keyof StagePoint, where: -1 | 0 | 1) => {
        const { min, max } = reach[coordinate];
        const value = clamp(snapToGrid(point[coordinate], event.shiftKey), min, max);
        if (where < 0) from[coordinate] = Math.min(value, to[coordinate]);
        if (where > 0) to[coordinate] = Math.max(value, from[coordinate]);
      };
      if (grip.kind === 'face') {
        move(grip.face.coordinate, grip.face.side);
      } else {
        const [across, up] = VIEW_COORDINATES[grip.view];
        move(across, grip.handle.across);
        move(up, grip.handle.up);
      }
      return { kind: 'zoneBox', zoneId, grabbed: box, box: { from, to } };
    },
  };
}

/**
 * The plane through the middle of the face that contains its normal and faces the camera most, so the face
 * follows the pointer along its normal.
 */
function facePlane(box: StageBox, face: ZoneFace, eye: THREE.Vector3): THREE.Plane {
  const { x, y, z } = facePoint(box, face);
  const middle = new THREE.Vector3(x, y, z);
  const normal = new THREE.Vector3();
  normal[face.coordinate] = 1;
  const toEye = eye.sub(middle);
  const facing = toEye.addScaledVector(normal, -toEye.dot(normal)).normalize();
  return new THREE.Plane().setFromNormalAndCoplanarPoint(facing, middle);
}
