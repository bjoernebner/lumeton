import * as THREE from 'three';
import type { AxisBox } from '../../show/fixtureDrawing';

/** For a fixture that is not selected. */
const PALE_OPACITY = 0.3;
const TIP_OPACITY = { pale: 0.6, strong: 1 } as const;
/** On the mounting side. Narrower if the box is. */
const TIP_M = { length: 0.08, width: 0.14 } as const;
/**
 * A truss clamp as a sign, not a real shape: a stem and a collar around a piece of pipe that runs along x.
 */
const CLAMP_M = {
  stem: 0.03,
  collar: 0.032,
  band: 0.03,
  pipe: 0.022,
  pipeLength: 0.18,
} as const;
/** The height of the clamp above the box. */
export const CLAMP_HEIGHT_M = CLAMP_M.stem + 2 * CLAMP_M.collar;
/** The number of straight pieces of the ring. */
const COLLAR_SIDES = 8;

/** As pairs of points for line segments. */
function unitBoxEdges(): Float32Array {
  const box = new THREE.BoxGeometry(1, 1, 1);
  const edges = new THREE.EdgesGeometry(box);
  const ends = Float32Array.from(edges.getAttribute('position').array);
  box.dispose();
  edges.dispose();
  return ends;
}

const BOX_EDGES = unitBoxEdges();
const EDGE_VERTICES = BOX_EDGES.length / 3;
/** The stem, two rings with the lines that join them, and two lines of pipe, with two points each. */
const CLAMP_VERTICES = 2 * (1 + 2 * COLLAR_SIDES + 2 + 2);
const TIP_VERTICES = 3;

const at = new THREE.Vector3();
const corner = new THREE.Vector3();

/** In stage coordinates, each with an opacity. */
class VertexBatch {
  readonly geometry = new THREE.BufferGeometry();
  private readonly position: THREE.BufferAttribute;
  private readonly color: THREE.BufferAttribute;
  private readonly ink: THREE.Color;
  private count = 0;

  constructor(ink: THREE.Color, capacity: number) {
    this.ink = ink;
    this.position = new THREE.BufferAttribute(new Float32Array(capacity * 3), 3);
    // The fourth number is the opacity. Three.js reads it if the vertex color has four values.
    this.color = new THREE.BufferAttribute(new Float32Array(capacity * 4), 4);
    this.geometry.setAttribute('position', this.position);
    this.geometry.setAttribute('color', this.color);
  }

  begin() {
    this.count = 0;
  }

  add(x: number, y: number, z: number, stageFromBox: THREE.Matrix4, opacity: number) {
    const index = this.count++;
    at.set(x, y, z).applyMatrix4(stageFromBox);
    this.position.setXYZ(index, at.x, at.y, at.z);
    this.color.setXYZW(index, this.ink.r, this.ink.g, this.ink.b, opacity);
  }

  end() {
    this.geometry.setDrawRange(0, this.count);
    this.position.needsUpdate = true;
    this.color.needsUpdate = true;
  }
}

/**
 * The boxes and clamps of all fixtures in two draw calls. They do not follow the light, so they are only
 * written when fixtures, selection, view or `outlines` change.
 */
export class StageBoxes {
  /** True only in the top view of a stage. */
  frontTip = false;
  private readonly stage: THREE.Object3D;
  private readonly ink: THREE.Color;
  private readonly edgeMaterial = new THREE.LineBasicMaterial({
    vertexColors: true,
    transparent: true,
  });
  private readonly tipMaterial = new THREE.MeshBasicMaterial({
    vertexColors: true,
    transparent: true,
    side: THREE.DoubleSide,
    depthWrite: false,
  });
  private edges: VertexBatch | null = null;
  private tips: VertexBatch | null = null;
  private meshes: THREE.Object3D[] = [];
  private capacity = 0;

  constructor(stage: THREE.Object3D, ink: string) {
    this.stage = stage;
    this.ink = new THREE.Color(ink);
  }

  /** The room only grows. */
  begin(boxes: number) {
    if (!this.edges || boxes > this.capacity) {
      this.clear();
      this.capacity = Math.max(boxes, 2 * this.capacity, 1);
      this.edges = new VertexBatch(this.ink, this.capacity * (EDGE_VERTICES + CLAMP_VERTICES));
      this.tips = new VertexBatch(this.ink, this.capacity * TIP_VERTICES);
      this.meshes = [
        new THREE.LineSegments(this.edges.geometry, this.edgeMaterial),
        new THREE.Mesh(this.tips.geometry, this.tipMaterial),
      ];
      for (const mesh of this.meshes) {
        // The vertices change, so a bounding sphere would be out of date.
        mesh.frustumCulled = false;
        this.stage.add(mesh);
      }
    }
    this.edges.begin();
    this.tips?.begin();
  }

  /**
   * `stageFromBox` takes the axes of the box into stage coordinates. With `mounting` the top has the clamp
   * and, in the top view, a tip towards -Y, the front of an unrotated fixture.
   */
  add(stageFromBox: THREE.Matrix4, { min, max }: AxisBox, strong: boolean, mounting: boolean) {
    const { edges, tips } = this;
    if (!edges || !tips) return;
    const edgeOpacity = strong ? 1 : PALE_OPACITY;
    const line = (a: THREE.Vector3Like, b: THREE.Vector3Like) => {
      edges.add(a.x, a.y, a.z, stageFromBox, edgeOpacity);
      edges.add(b.x, b.y, b.z, stageFromBox, edgeOpacity);
    };
    for (let i = 0; i < EDGE_VERTICES; i++) {
      corner.fromArray(BOX_EDGES, 3 * i);
      edges.add(
        corner.x > 0 ? max.x : min.x,
        corner.y > 0 ? max.y : min.y,
        corner.z > 0 ? max.z : min.z,
        stageFromBox,
        edgeOpacity,
      );
    }
    if (!mounting) return;
    const x = (min.x + max.x) / 2;
    const y = (min.y + max.y) / 2;
    const { stem, collar, band, pipe, pipeLength } = CLAMP_M;
    const z = max.z + stem + collar;
    line({ x, y, z: max.z }, { x, y, z: max.z + stem });
    for (const ring of [x - band / 2, x + band / 2]) {
      for (let side = 0; side < COLLAR_SIDES; side++) {
        const from = (2 * Math.PI * side) / COLLAR_SIDES;
        const to = (2 * Math.PI * (side + 1)) / COLLAR_SIDES;
        line(
          { x: ring, y: y + collar * Math.sin(from), z: z - collar * Math.cos(from) },
          { x: ring, y: y + collar * Math.sin(to), z: z - collar * Math.cos(to) },
        );
      }
    }
    for (const height of [z - collar, z + collar]) {
      line({ x: x - band / 2, y, z: height }, { x: x + band / 2, y, z: height });
    }
    for (const height of [z - pipe, z + pipe]) {
      line({ x: x - pipeLength / 2, y, z: height }, { x: x + pipeLength / 2, y, z: height });
    }
    if (!this.frontTip) return;
    const tipOpacity = TIP_OPACITY[strong ? 'strong' : 'pale'];
    const half = Math.min(TIP_M.width, max.x - min.x) / 2;
    tips.add(x - half, min.y, max.z, stageFromBox, tipOpacity);
    tips.add(x, min.y - TIP_M.length, max.z, stageFromBox, tipOpacity);
    tips.add(x + half, min.y, max.z, stageFromBox, tipOpacity);
  }

  /** Draws the boxes added since `begin`. */
  end() {
    this.edges?.end();
    this.tips?.end();
  }

  private clear() {
    for (const mesh of this.meshes) mesh.removeFromParent();
    this.edges?.geometry.dispose();
    this.tips?.geometry.dispose();
  }

  dispose() {
    this.clear();
    this.edgeMaterial.dispose();
    this.tipMaterial.dispose();
  }
}
