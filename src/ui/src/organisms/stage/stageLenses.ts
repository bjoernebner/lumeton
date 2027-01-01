import * as THREE from 'three';
import { LENS_SIDES, type LensSize } from '../../lib/fixtureLens';
import type { StageLightPicture } from './stageLightPicture';

const EDGE_PX = 1;
/** Limits the edge to this share of the can's diameter on the screen, so a far cell keeps its color. */
const EDGE_MOST_OF_DIAMETER = 0.08;

/** Pushes a filled side back in depth, so it does not hide a line on its corner. */
const BEHIND_RIMS = { polygonOffset: true, polygonOffsetFactor: 1, polygonOffsetUnits: 1 } as const;

/** Parts of one index over the same vertices. */
interface CanGeometry {
  readonly wall: THREE.BufferGeometry;
  readonly face: THREE.BufferGeometry;
  readonly whole: THREE.BufferGeometry;
}

/** A unit cylinder along Z with its face towards -Z. Every draw uses its own range of the index. */
function canRanges(): CanGeometry {
  const can = new THREE.CylinderGeometry(0.5, 0.5, 1, LENS_SIDES).rotateX(Math.PI / 2);
  // The index of the cylinder has the wall first (two triangles per side), then the cap at +Y, then the cap
  // at -Y, which the turn points to -Z.
  const wallCount = LENS_SIDES * 6;
  const capCount = LENS_SIDES * 3;
  const range = (start: number, count: number) => {
    const part = new THREE.BufferGeometry();
    part.setIndex(can.index);
    for (const [name, attribute] of Object.entries(can.attributes)) {
      part.setAttribute(name, attribute);
    }
    part.setDrawRange(start, count);
    return part;
  };
  return {
    wall: range(0, wallCount + capCount),
    face: range(wallCount + capCount, capCount),
    whole: range(0, wallCount + 2 * capCount),
  };
}

/**
 * Draws the back of the can again, with every vertex pushed outwards on the screen by the width of the edge.
 * It shows as a line around the can and nowhere on it. `viewSize` is in pixels.
 */
function edgeMaterial(viewSize: { value: THREE.Vector2 }): THREE.ShaderMaterial {
  return new THREE.ShaderMaterial({
    side: THREE.BackSide,
    uniforms: { viewSize },
    // three.js declares `instanceColor` for a mesh with a color per instance.
    vertexShader: `uniform vec2 viewSize; varying vec3 vEdgeColor;
void main(){
  vEdgeColor = instanceColor;
  mat4 viewFromCan = modelViewMatrix * instanceMatrix;
  vec4 at = projectionMatrix * viewFromCan * vec4(position, 1.0);
  vec4 middle = projectionMatrix * viewFromCan * vec4(0.0, 0.0, 0.0, 1.0);
  float diameterPx = projectionMatrix[1][1] * length(instanceMatrix[0].xyz) / middle.w
    * 0.5 * viewSize.y;
  float edgePx = min(${EDGE_PX.toFixed(1)}, ${EDGE_MOST_OF_DIAMETER.toFixed(2)} * diameterPx);
  vec2 away = (at.xy / at.w - middle.xy / middle.w) * viewSize;
  float far = length(away);
  if (far > 0.0001) at.xy += away / far * edgePx * 2.0 / viewSize * at.w;
  gl_Position = at;
}`,
    fragmentShader: `varying vec3 vEdgeColor;
void main(){ gl_FragColor = vec4(vEdgeColor, 1.0);
#include <colorspace_fragment>
}`,
  });
}

/** As pairs of points for line segments, through the corners of the sides. */
function canRims(): Float32Array {
  const ends: number[] = [];
  const corner = (side: number, z: number) => {
    const angle = (2 * Math.PI * side) / LENS_SIDES;
    ends.push(0.5 * Math.sin(angle), 0.5 * Math.cos(angle), z);
  };
  for (const z of [-0.5, 0.5]) {
    for (let side = 0; side < LENS_SIDES; side++) {
      corner(side, z);
      corner(side + 1, z);
    }
  }
  return Float32Array.from(ends);
}

/**
 * The rims fade on a small can, as its edge gets thinner. Lines are no instanced mesh, so the shader reads
 * the matrix and the color of each can itself.
 */
function rimMaterial(viewSize: { value: THREE.Vector2 }): THREE.ShaderMaterial {
  return new THREE.ShaderMaterial({
    transparent: true,
    depthWrite: false,
    uniforms: { viewSize },
    vertexShader: `attribute mat4 instanceMatrix; attribute vec3 instanceColor;
uniform vec2 viewSize; varying float vShown; varying vec3 vEdgeColor;
void main(){
  vEdgeColor = instanceColor;
  mat4 viewFromCan = modelViewMatrix * instanceMatrix;
  vec4 middle = projectionMatrix * viewFromCan * vec4(0.0, 0.0, 0.0, 1.0);
  float diameterPx = projectionMatrix[1][1] * length(instanceMatrix[0].xyz) / middle.w
    * 0.5 * viewSize.y;
  vShown = min(1.0, ${EDGE_MOST_OF_DIAMETER.toFixed(2)} * diameterPx / ${EDGE_PX.toFixed(1)});
  gl_Position = projectionMatrix * viewFromCan * vec4(position, 1.0);
}`,
    fragmentShader: `varying float vShown; varying vec3 vEdgeColor;
void main(){ gl_FragColor = vec4(vEdgeColor, vShown);
#include <colorspace_fragment>
}`,
  });
}

/** With room for a fixed number of lenses. */
class LensMeshes {
  readonly walls: THREE.InstancedMesh;
  readonly faces: THREE.InstancedMesh;
  readonly edges: THREE.InstancedMesh;
  /** Uses the matrices of the walls and the colors of the edges. */
  readonly rims: THREE.LineSegments<THREE.InstancedBufferGeometry>;
  /** Hides the light behind the cans in the light picture. Uses the matrices of the walls. */
  readonly hiding: THREE.InstancedMesh;

  constructor(
    geometry: CanGeometry,
    materials: {
      wall: THREE.Material;
      face: THREE.Material;
      edge: THREE.Material;
      rim: THREE.Material;
      hides: THREE.Material;
    },
    capacity: number,
  ) {
    this.walls = new THREE.InstancedMesh(geometry.wall, materials.wall, capacity);
    this.faces = new THREE.InstancedMesh(geometry.face, materials.face, capacity);
    this.edges = new THREE.InstancedMesh(geometry.whole, materials.edge, capacity);
    for (const mesh of this.meshes) {
      // Set before the first draw, so the shader is built with a color per instance.
      mesh.instanceColor = new THREE.InstancedBufferAttribute(new Float32Array(capacity * 3), 3);
    }
    const rims = new THREE.InstancedBufferGeometry();
    rims.setAttribute('position', new THREE.BufferAttribute(canRims(), 3));
    rims.setAttribute('instanceMatrix', this.walls.instanceMatrix);
    if (this.edges.instanceColor) rims.setAttribute('instanceColor', this.edges.instanceColor);
    rims.instanceCount = 0;
    this.rims = new THREE.LineSegments(rims, materials.rim);
    for (const object of [...this.meshes, this.rims]) {
      // Moving heads turn every frame, so a bounding sphere would always be out of date.
      object.frustumCulled = false;
    }
    this.hiding = new THREE.InstancedMesh(geometry.whole, materials.hides, 0);
    this.hiding.instanceMatrix = this.walls.instanceMatrix;
    this.hiding.frustumCulled = false;
    for (const mesh of this.meshes) mesh.count = 0;
  }

  get meshes(): readonly THREE.InstancedMesh[] {
    return [this.walls, this.faces, this.edges];
  }

  show(count: number) {
    for (const mesh of this.meshes) {
      mesh.count = count;
      mesh.visible = count > 0;
      mesh.instanceMatrix.needsUpdate = true;
      if (mesh.instanceColor) mesh.instanceColor.needsUpdate = true;
    }
    this.rims.geometry.instanceCount = count;
    this.rims.visible = count > 0;
    this.hiding.count = count;
  }

  dispose() {
    for (const mesh of this.meshes) {
      mesh.removeFromParent();
      mesh.dispose();
    }
    this.hiding.removeFromParent();
    this.hiding.dispose();
    this.rims.removeFromParent();
    this.rims.geometry.dispose();
  }
}

/** `fits`: the open group could hold the light, but does not. `unfit`: it cannot hold it. */
export type LensEdge = 'plain' | 'picked' | 'fits' | 'unfit';

const placed = new THREE.Matrix4();
const lensScale = new THREE.Matrix4();

/**
 * All lenses of the stage as instanced meshes, so the number of draw calls does not grow with the rig. The
 * cans are dark, so the light stands out.
 */
export class StageLenses {
  /** For the wall of a can. */
  readonly bodyColor: THREE.Color;
  /** For a face without light. */
  readonly unlitColor: THREE.Color;
  /** For the edge and the rims. */
  private readonly edgeColors: Readonly<Record<LensEdge, THREE.Color>>;
  private readonly stage: THREE.Object3D;
  private readonly lightPicture: StageLightPicture;
  private readonly geometry = canRanges();
  /**
   * White, so the color of the instance shows unchanged. Pushed back a little, so the rims on the corners
   * draw over them.
   */
  private readonly wallMaterial = new THREE.MeshBasicMaterial({ color: 0xffffff, ...BEHIND_RIMS });
  private readonly faceMaterial = new THREE.MeshBasicMaterial({ color: 0xffffff, ...BEHIND_RIMS });
  private readonly viewSize = { value: new THREE.Vector2(1000, 1000) };
  private readonly edgeMaterial: THREE.ShaderMaterial;
  private readonly rimMaterial: THREE.ShaderMaterial;
  private meshes: LensMeshes | null = null;
  private capacity = 0;
  private count = 0;

  constructor(
    stage: THREE.Object3D,
    lightPicture: StageLightPicture,
    colors: { body: string; unlit: string; edge: string; pickedEdge: string; unfitEdge: string },
  ) {
    this.stage = stage;
    this.lightPicture = lightPicture;
    this.bodyColor = new THREE.Color(colors.body);
    this.unlitColor = new THREE.Color(colors.unlit);
    this.edgeColors = {
      plain: new THREE.Color(colors.edge),
      picked: new THREE.Color(colors.pickedEdge),
      fits: new THREE.Color(colors.edge),
      unfit: new THREE.Color(colors.unfitEdge),
    };
    this.edgeMaterial = edgeMaterial(this.viewSize);
    this.rimMaterial = rimMaterial(this.viewSize);
  }

  /** The color of the open group. */
  setFitsColor(color: THREE.Color) {
    this.edgeColors.fits.copy(color);
  }

  /** In pixels, for the width of the edges. */
  setViewSize(width: number, height: number) {
    this.viewSize.value.set(width, height);
  }

  /** Only grows, so moving a fixture does not allocate. */
  reserve(lenses: number) {
    if (this.meshes && lenses <= this.capacity) return;
    this.capacity = Math.max(lenses, 2 * this.capacity, 1);
    this.meshes?.dispose();
    this.meshes = new LensMeshes(
      this.geometry,
      {
        wall: this.wallMaterial,
        face: this.faceMaterial,
        edge: this.edgeMaterial,
        rim: this.rimMaterial,
        hides: this.lightPicture.hides,
      },
      this.capacity,
    );
    this.stage.add(...this.meshes.meshes, this.meshes.rims);
    this.lightPicture.stage.add(this.meshes.hiding);
  }

  /** Starts a frame without lenses. */
  begin() {
    this.count = 0;
  }

  /** `stageFromPart` is the matrix of the part on the stage. The face looks along the part's -Z. */
  add(
    stageFromPart: THREE.Matrix4,
    size: LensSize,
    wall: THREE.Color,
    face: THREE.Color,
    edge: LensEdge,
  ) {
    const meshes = this.meshes;
    if (!meshes || this.count >= this.capacity) return;
    const index = this.count++;
    lensScale.makeScale(size.diameter, size.diameter, size.length);
    placed.multiplyMatrices(stageFromPart, lensScale);
    for (const mesh of meshes.meshes) mesh.setMatrixAt(index, placed);
    meshes.walls.setColorAt(index, wall);
    meshes.faces.setColorAt(index, face);
    meshes.edges.setColorAt(index, this.edgeColors[edge]);
  }

  /** Draws the lenses added since `begin`. */
  end() {
    this.meshes?.show(this.count);
  }

  dispose() {
    this.meshes?.dispose();
    this.geometry.wall.dispose();
    this.geometry.face.dispose();
    this.geometry.whole.dispose();
    this.wallMaterial.dispose();
    this.faceMaterial.dispose();
    this.edgeMaterial.dispose();
    this.rimMaterial.dispose();
  }
}
