import * as THREE from 'three';
import { Line2 } from 'three/addons/lines/Line2.js';
import { LineGeometry } from 'three/addons/lines/LineGeometry.js';
import { LineMaterial } from 'three/addons/lines/LineMaterial.js';
import type { StageContent } from './stageContent';
import type { StageLightPicture } from './stageLightPicture';

/** In meters. */
export type StageSides = Pick<StageContent, 'width' | 'depth' | 'height'>;

/** Stage coordinates have Z up and +Y upstage. Three.js has Y up and the audience at +Z. */
export function toWorld(x: number, y: number, z: number): THREE.Vector3 {
  return new THREE.Vector3(x, z, -y);
}

/** Reads a design token. */
export function token(host: HTMLElement, name: string): string {
  return getComputedStyle(host).getPropertyValue(name).trim();
}

/** In pixels. Every other line is one pixel wide. */
const FRONT_EDGE_PX = 2;

/** In meters, fine enough for the size of a fixture. */
const TYPE_GRID_M = 0.1;

/**
 * The empty stage: floor, meter grid, edge and the dashed volume up to the stage height. All of it is gray,
 * so the only color on the stage is the light. A fixture type alone (height 0) has no floor, only a line grid
 * with the axis x in red and y in green.
 */
export class StageRoom {
  private readonly group = new THREE.Group();
  private readonly lightPicture: StageLightPicture;
  /** The floor again in the light picture, where it hides the light below it. */
  private hidingFloor: THREE.Mesh | null = null;
  private readonly host: HTMLElement;
  private readonly dark: boolean;

  /** `dark` for a stage that shows the light of the show. */
  constructor(
    stage: THREE.Object3D,
    lightPicture: StageLightPicture,
    host: HTMLElement,
    dark: boolean,
  ) {
    this.lightPicture = lightPicture;
    this.host = host;
    this.dark = dark;
    stage.add(this.group);
  }

  build(size: StageSides) {
    this.clear();
    if (size.height === 0) this.buildTypeGrid(size);
    else this.buildStage(size);
  }

  private buildTypeGrid({ width, depth }: StageSides) {
    const { host } = this;
    const halfW = width / 2;
    const halfD = depth / 2;
    const steps = (half: number) => Math.round(half / TYPE_GRID_M);
    const grid: THREE.Vector3[] = [];
    for (let i = -steps(halfW); i <= steps(halfW); i++) {
      if (i === 0) continue;
      const x = i * TYPE_GRID_M;
      grid.push(new THREE.Vector3(x, -halfD, 0), new THREE.Vector3(x, halfD, 0));
    }
    for (let i = -steps(halfD); i <= steps(halfD); i++) {
      if (i === 0) continue;
      const y = i * TYPE_GRID_M;
      grid.push(new THREE.Vector3(-halfW, y, 0), new THREE.Vector3(halfW, y, 0));
    }
    const lines = new THREE.LineSegments(
      new THREE.BufferGeometry().setFromPoints(grid),
      new THREE.LineBasicMaterial({ color: token(host, '--ui-print-line') }),
    );
    const axis = (from: THREE.Vector3, to: THREE.Vector3, color: string) =>
      new THREE.Line(
        new THREE.BufferGeometry().setFromPoints([from, to]),
        new THREE.LineBasicMaterial({ color: token(host, color) }),
      );
    this.group.add(
      lines,
      axis(new THREE.Vector3(-halfW, 0, 0), new THREE.Vector3(halfW, 0, 0), '--ui-accent-red'),
      axis(new THREE.Vector3(0, -halfD, 0), new THREE.Vector3(0, halfD, 0), '--ui-accent-green'),
    );
  }

  private buildStage({ width, depth, height }: StageSides) {
    const { host } = this;
    const halfW = width / 2;
    const halfD = depth / 2;
    const floor = new THREE.Mesh(
      new THREE.PlaneGeometry(width, depth),
      new THREE.MeshBasicMaterial({
        color: token(host, this.dark ? '--ui-panel-deep' : '--ui-panel-raised'),
      }),
    );
    const grid: THREE.Vector3[] = [];
    for (let x = Math.ceil(-halfW); x <= halfW; x++) {
      grid.push(new THREE.Vector3(x, -halfD, 0), new THREE.Vector3(x, halfD, 0));
    }
    for (let y = Math.ceil(-halfD); y <= halfD; y++) {
      grid.push(new THREE.Vector3(-halfW, y, 0), new THREE.Vector3(halfW, y, 0));
    }
    const lines = new THREE.LineSegments(
      new THREE.BufferGeometry().setFromPoints(grid),
      new THREE.LineBasicMaterial({
        color: token(host, this.dark ? '--ui-panel-raised' : '--ui-print-line'),
      }),
    );
    const edge = new THREE.LineLoop(
      new THREE.BufferGeometry().setFromPoints([
        new THREE.Vector3(-halfW, -halfD, 0),
        new THREE.Vector3(halfW, -halfD, 0),
        new THREE.Vector3(halfW, halfD, 0),
        new THREE.Vector3(-halfW, halfD, 0),
      ]),
      new THREE.LineBasicMaterial({ color: token(host, '--ui-print-line') }),
    );
    // Only a line drawn as a mesh can be two pixels wide. Pulled forward, so the floor does not hide it.
    const front = new Line2(
      new LineGeometry().setPositions([-halfW, -halfD, 0, halfW, -halfD, 0]),
      new LineMaterial({
        color: token(host, '--ui-ink-muted'),
        linewidth: FRONT_EDGE_PX,
        polygonOffset: true,
        polygonOffsetFactor: -2,
        polygonOffsetUnits: -2,
      }),
    );
    // Lines draw over the floor at the same height.
    lines.position.z = edge.position.z = front.position.z = 0.001;
    // The volume draws over the floor, and the front edge over the volume. From above, the dashes at the top
    // of the stage lie exactly on the front edge, so depth alone does not decide.
    floor.renderOrder = lines.renderOrder = edge.renderOrder = -2;
    this.group.add(floor, lines, edge, front);
    this.hidingFloor = new THREE.Mesh(floor.geometry, this.lightPicture.hides);
    this.lightPicture.stage.add(this.hidingFloor);
    const box = new THREE.BoxGeometry(width, depth, height);
    const volume = new THREE.LineSegments(
      new THREE.EdgesGeometry(box),
      new THREE.LineDashedMaterial({
        color: token(host, '--ui-panel-control'),
        dashSize: 0.2,
        gapSize: 0.2,
        depthWrite: false,
      }),
    );
    box.dispose();
    volume.position.z = height / 2;
    volume.computeLineDistances();
    volume.renderOrder = -1;
    this.group.add(volume);
  }

  clear() {
    this.hidingFloor?.removeFromParent();
    for (const child of [...this.group.children]) {
      disposeMesh(child);
      child.removeFromParent();
    }
  }
}

function disposeMesh(object: THREE.Object3D) {
  if (!(object instanceof THREE.Mesh || object instanceof THREE.Line)) return;
  object.geometry.dispose();
  const materials: THREE.Material[] = Array.isArray(object.material)
    ? object.material
    : [object.material];
  for (const material of materials) material.dispose();
}
