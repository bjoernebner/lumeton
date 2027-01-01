import * as THREE from 'three';
import { clamp } from '../../lib/clamp';
import type { StageOrthoView } from '../../lib/beamDirection';
import type { StagePoint } from '../../protocol/wireTypes';
import type { StageCamera } from './stageCamera';

/** In pixels from the top left corner of the canvas. */
export interface ScreenPoint {
  readonly x: number;
  readonly y: number;
}

/** On the canvas, in pixels. */
export interface ScreenBox {
  readonly left: number;
  readonly top: number;
  readonly right: number;
  readonly bottom: number;
}

/** The stage axis each straight view looks along. A drag moves in the plane across it. */
export const VIEW_AXIS: Record<StageOrthoView, THREE.Vector3> = {
  top: new THREE.Vector3(0, 0, 1),
  front: new THREE.Vector3(0, 1, 0),
  side: new THREE.Vector3(1, 0, 0),
};

const projected = new THREE.Vector3();
const beside = new THREE.Vector3();

/**
 * Converts between the canvas, world space (Three.js) and stage coordinates (the show, see `toWorld` in
 * `stageRoom.ts`) under the current camera.
 */
export class StageProjection {
  /** Fixed, because the stage never moves. */
  readonly stageFromWorld: THREE.Matrix4;
  private readonly canvas: HTMLCanvasElement;
  private readonly stage: THREE.Object3D;
  private readonly camera: StageCamera;
  private readonly raycaster = new THREE.Raycaster();

  constructor(canvas: HTMLCanvasElement, stage: THREE.Object3D, camera: StageCamera) {
    this.canvas = canvas;
    this.stage = stage;
    this.camera = camera;
    this.stageFromWorld = stage.matrixWorld.clone().invert();
  }

  pixelAt(event: MouseEvent): ScreenPoint {
    const rect = this.canvas.getBoundingClientRect();
    return { x: event.clientX - rect.left, y: event.clientY - rect.top };
  }

  /** Null behind the camera. */
  toScreen(world: THREE.Vector3): ScreenPoint | null {
    const { clientWidth, clientHeight } = this.canvas;
    projected.copy(world).project(this.camera.current);
    if (projected.z > 1) return null;
    return {
      x: (projected.x * 0.5 + 0.5) * clientWidth,
      y: (-projected.y * 0.5 + 0.5) * clientHeight,
    };
  }

  /** Null behind the camera. */
  stageToScreen({ x, y, z }: StagePoint): ScreenPoint | null {
    return this.toScreen(this.stage.localToWorld(new THREE.Vector3(x, y, z)));
  }

  /** For a length across the view at a point in world space; 0 behind the camera. */
  pixelsPerMeterAt(world: THREE.Vector3): number {
    const center = this.toScreen(world);
    beside.setFromMatrixColumn(this.camera.current.matrixWorld, 0).normalize().add(world);
    const side = this.toScreen(beside);
    return center && side ? Math.hypot(side.x - center.x, side.y - center.y) : 0;
  }

  toStage(world: THREE.Vector3): THREE.Vector3 {
    return this.stage.worldToLocal(world.clone());
  }

  /** The position of the camera in stage coordinates. */
  eye(): THREE.Vector3 {
    return this.toStage(this.camera.current.position);
  }

  /** From 0 to 1, for a direction in stage coordinates. */
  shareAcrossView(direction: THREE.Vector3): number {
    const { x, y } = direction
      .clone()
      .transformDirection(this.stage.matrixWorld)
      .transformDirection(this.camera.current.matrixWorldInverse);
    return Math.hypot(x, y);
  }

  /** In world space, from what the camera looks at towards the camera. */
  towardsViewer(): THREE.Vector3 {
    return new THREE.Vector3().setFromMatrixColumn(this.camera.current.matrixWorld, 2);
  }

  /** In world space. */
  aim(event: MouseEvent): THREE.Raycaster {
    const rect = this.canvas.getBoundingClientRect();
    const pointer = new THREE.Vector2(
      ((event.clientX - rect.left) / rect.width) * 2 - 1,
      -((event.clientY - rect.top) / rect.height) * 2 + 1,
    );
    this.raycaster.setFromCamera(pointer, this.camera.current);
    return this.raycaster;
  }

  /** In stage coordinates. */
  stageRay(event: MouseEvent): THREE.Ray {
    return this.aim(event).ray.clone().applyMatrix4(this.stageFromWorld);
  }

  /** The plane and the result are in stage coordinates. */
  pointOnPlane(event: MouseEvent, plane: THREE.Plane): THREE.Vector3 | null {
    return this.stageRay(event).intersectPlane(plane, new THREE.Vector3());
  }

  /**
   * Where on the axis through `center` the pointer's ray passes closest, in meters from `center`. All in
   * world space. Null while the view looks along the axis.
   */
  alongAxis(event: MouseEvent, center: THREE.Vector3, axis: THREE.Vector3): number | null {
    const { origin, direction } = this.aim(event).ray;
    const across = axis.dot(direction);
    const denominator = 1 - across * across;
    if (denominator < 1e-6) return null;
    const between = center.clone().sub(origin);
    return (across * direction.dot(between) - axis.dot(between)) / denominator;
  }
}

/** In pixels, to the segment from `p` to `q`. */
export function distanceToSegment(point: ScreenPoint, p: ScreenPoint, q: ScreenPoint): number {
  const dx = q.x - p.x;
  const dy = q.y - p.y;
  const lengthSquared = dx * dx + dy * dy;
  const share =
    lengthSquared === 0
      ? 0
      : clamp(((point.x - p.x) * dx + (point.y - p.y) * dy) / lengthSquared, 0, 1);
  return Math.hypot(point.x - (p.x + share * dx), point.y - (p.y + share * dy));
}
