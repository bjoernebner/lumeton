import * as THREE from 'three';
import { placeOnPixel } from './overlayPlace';
import { showsAcross } from './stageAxes';
import type { StageProjection } from './stageProjection';

/** Between the front edge of the stage and the word. */
const AIR_PX = 8;
/** The direction of the front edge on the screen is measured this far from its middle, in meters. */
const EDGE_PROBE_M = 0.1;

export class AudienceTag {
  private readonly element = document.createElement('div');

  constructor(host: HTMLElement) {
    this.element.className = 'stage3d-tag is-quiet';
    this.element.textContent = 'audience';
    this.element.hidden = true;
    host.append(this.element);
  }

  /**
   * Far enough from the front edge that the word does not touch it. Hidden where the view looks along the
   * depth of the stage.
   */
  place(depth: number, projection: StageProjection) {
    const { element } = this;
    const y = -depth / 2;
    const middle = projection.stageToScreen({ x: 0, y, z: 0 });
    const beside = projection.stageToScreen({ x: EDGE_PROBE_M, y, z: 0 });
    const before = projection.stageToScreen({ x: 0, y: y - EDGE_PROBE_M, z: 0 });
    const upstage = new THREE.Vector3(0, 1, 0);
    element.hidden =
      !middle || !beside || !before || !showsAcross(projection.shareAcrossView(upstage));
    if (!middle || !beside || !before || element.hidden) return;
    const from = new THREE.Vector2(middle.x, middle.y);
    const forward = new THREE.Vector2(before.x, before.y).sub(from).normalize();
    const edge = new THREE.Vector2(beside.x, beside.y).sub(from).normalize();
    // Square to the edge on the screen. Seen end on, the edge has no direction.
    const square = forward.clone().addScaledVector(edge, -forward.dot(edge)).normalize();
    const { offsetWidth, offsetHeight } = element;
    const reach =
      (Math.abs(square.x) * offsetWidth + Math.abs(square.y) * offsetHeight) / 2 + AIR_PX;
    // The flatter `forward` runs along the edge, the farther the word must go to clear it.
    const at = from.addScaledVector(forward, reach / Math.max(forward.dot(square), 0.25));
    placeOnPixel(element, at.x - offsetWidth / 2, at.y - offsetHeight / 2);
  }

  dispose() {
    this.element.remove();
  }
}
