import * as THREE from 'three';
import type { StageOrthoView } from '../../lib/beamDirection';
import { BOX_EDGES, boxCorners } from '../../lib/boxCorners';
import { maskFactorAt, ZONE_AXIS_COORDINATE } from '../../lib/maskFactor';
import type { Mask, StageBox, StagePoint } from '../../protocol/wireTypes';
import type { StageView } from '../../state/uiLayout';
import {
  boxMiddle,
  facePoint,
  handlePoint,
  VIEW_COORDINATES,
  ZONE_HANDLES,
  type ZoneFace,
} from './zoneBoxGeometry';

/** The zone of the open group, or the selected one. */
export interface StageZone {
  /** Null for `All`, which has no id. */
  readonly zoneId: string | null;
  readonly name: string;
  readonly box: StageBox;
  readonly selected: boolean;
  /** It has handles while it is selected. False for `All`, whose box is the whole stage. */
  readonly editable: boolean;
  /**
   * Set for `All`: its box is the whole stage, so the frame of the stage takes the color of the open group.
   * Null draws the outline in Ink.
   */
  readonly groupColor: string | null;
  /** The mask of the open group on this zone. */
  readonly mask: { readonly mask: Mask; readonly color: string } | null;
}

/** In pixels, at any zoom. */
const HANDLE_PX = 8;
/** At full weight. The second one is for a view that looks along the axis of the mask. */
const MASK_ALPHA = 0.32;
const FLAT_MASK_ALPHA = 0.12;
const TEXTURE_PX = 64;
/** At full weight in the perspective. Faint, so the filled lamps inside stay visible. */
const BODY_ALPHA = 0.16;
/** Along the axis of the mask, so a mirrored mask can peak in the middle. */
const BODY_SLICES = 10;
/** Above the fixtures and the dashed stage volume, which may lie on the same line. */
const RENDER_ORDER = { mask: 1, outline: 2, handles: 3 } as const;

type MaskMesh = THREE.Mesh<THREE.BufferGeometry, THREE.MeshBasicMaterial>;

const vectorOf = ({ x, y, z }: StagePoint) => new THREE.Vector3(x, y, z);

/**
 * The outline of the zone, dashed for `All`, with its handles and the mask of the open group. A straight view
 * has handles at the corners and sides and shows the mask as a gradient. The perspective has one handle per
 * face (see `showFaces`) and shows the mask as a faint body.
 */
export class ZoneBoxModel {
  private readonly group = new THREE.Group();
  private readonly outline: THREE.LineSegments<THREE.BufferGeometry, THREE.LineBasicMaterial>;
  private readonly handles: THREE.Points<THREE.BufferGeometry, THREE.PointsMaterial> | null;
  private readonly fill: MaskMesh | null;

  readonly zone: StageZone;
  readonly view: StageView;

  constructor(
    zone: StageZone,
    view: StageView,
    colors: { ink: string; muted: string },
    stage: THREE.Object3D,
  ) {
    this.zone = zone;
    this.view = view;
    this.outline = boxOutline(zone, colors);
    this.group.add(this.outline);

    this.handles = zone.editable && zone.selected ? handlePoints(colors.ink) : null;
    if (this.handles) {
      this.group.add(this.handles);
      if (view !== 'perspective') {
        const points = ZONE_HANDLES.map((handle) => vectorOf(handlePoint(zone.box, view, handle)));
        this.handles.geometry.setFromPoints(points);
      } else {
        // Room for all six faces: a geometry never grows, and `showFaces` changes their number.
        this.handles.geometry.setFromPoints(Array.from({ length: 6 }, () => new THREE.Vector3()));
      }
    }

    this.fill = zone.mask && maskMesh(zone.box, view, zone.mask.mask, zone.mask.color);
    if (this.fill) this.group.add(this.fill);
    stage.add(this.group);
  }

  /** Only in the perspective. The other faces have no handle. */
  showFaces(faces: readonly ZoneFace[]) {
    const points = faces.map((face) => vectorOf(facePoint(this.zone.box, face)));
    this.handles?.geometry.setFromPoints(points).setDrawRange(0, points.length);
  }

  dispose() {
    this.group.removeFromParent();
    this.fill?.material.map?.dispose();
    for (const drawn of [this.outline, this.handles, this.fill]) {
      drawn?.geometry.dispose();
      drawn?.material.dispose();
    }
  }
}

function boxOutline(
  { zoneId, groupColor, selected, box }: StageZone,
  colors: { ink: string; muted: string },
) {
  const isAll = zoneId === null;
  const color = (isAll && groupColor) || (selected ? colors.ink : colors.muted);
  const corners = boxCorners(box.from, box.to).map(vectorOf);
  const ends = BOX_EDGES.flat().flatMap((corner) => corners[corner] ?? []);
  const outline = new THREE.LineSegments(
    new THREE.BufferGeometry().setFromPoints(ends),
    isAll
      ? new THREE.LineDashedMaterial({ color, dashSize: 0.25, gapSize: 0.18, depthTest: false })
      : new THREE.LineBasicMaterial({ color, depthTest: false }),
  );
  if (isAll) outline.computeLineDistances();
  outline.renderOrder = RENDER_ORDER.outline;
  return outline;
}

/** The caller sets their places. */
function handlePoints(color: string) {
  const handles = new THREE.Points(
    new THREE.BufferGeometry(),
    new THREE.PointsMaterial({ color, size: HANDLE_PX, sizeAttenuation: false, depthTest: false }),
  );
  handles.renderOrder = RENDER_ORDER.handles;
  return handles;
}

/** In the middle of the box: a body in the perspective, else a plane. */
function maskMesh(box: StageBox, view: StageView, mask: Mask, color: string): MaskMesh {
  const mesh =
    view === 'perspective' ? maskBody(box, mask, color) : maskPlane(box, view, mask, color);
  mesh.renderOrder = RENDER_ORDER.mask;
  mesh.position.copy(boxMiddle(box));
  // From above, the plane lies on the floor of the box.
  if (view === 'top') mesh.position.z = box.from.z;
  return mesh;
}

/** A flat box keeps a small thickness, which a mesh needs. */
const lengthOf = ({ from, to }: StageBox, coordinate: keyof StagePoint) =>
  Math.max(to[coordinate] - from[coordinate], 0.001);

/**
 * All six faces of the box in the group color, each point as strong as the mask at its place along the axis.
 */
function maskBody(box: StageBox, mask: Mask, color: string): MaskMesh {
  const along = ZONE_AXIS_COORDINATE[mask.axis];
  const slices = (coordinate: keyof StagePoint) => (coordinate === along ? BODY_SLICES : 1);
  const geometry = new THREE.BoxGeometry(
    lengthOf(box, 'x'),
    lengthOf(box, 'y'),
    lengthOf(box, 'z'),
    slices('x'),
    slices('y'),
    slices('z'),
  );
  const tint = new THREE.Color(color);
  const position = geometry.getAttribute('position');
  const colors = new Float32Array(position.count * 4);
  for (let i = 0; i < position.count; i++) {
    const share = position.getComponent(i, 'xyz'.indexOf(along)) / lengthOf(box, along) + 0.5;
    colors.set([tint.r, tint.g, tint.b, maskFactorAt(mask, share) * BODY_ALPHA], i * 4);
  }
  geometry.setAttribute('color', new THREE.BufferAttribute(colors, 4));
  return new THREE.Mesh(geometry, maskMaterial({ vertexColors: true }));
}

/** A gradient along the axis of the mask, or an even fill when the view looks along that axis. */
function maskPlane(box: StageBox, view: StageOrthoView, mask: Mask, color: string): MaskMesh {
  const [across, up] = VIEW_COORDINATES[view];
  const along = ZONE_AXIS_COORDINATE[mask.axis];
  const runsIntoView = along !== across && along !== up;
  const mesh = new THREE.Mesh(
    new THREE.PlaneGeometry(lengthOf(box, across), lengthOf(box, up)),
    maskMaterial(
      runsIntoView
        ? { color, opacity: FLAT_MASK_ALPHA }
        : { color, map: gradientTexture(mask, along === across ? 'across' : 'up') },
    ),
  );
  // Turns the plane so its axes match the two coordinates of the view.
  if (view !== 'top') mesh.rotation.set(Math.PI / 2, 0, view === 'side' ? Math.PI / 2 : 0, 'ZYX');
  return mesh;
}

/** Visible from both sides and through everything. */
function maskMaterial(look: THREE.MeshBasicMaterialParameters): THREE.MeshBasicMaterial {
  return new THREE.MeshBasicMaterial({
    ...look,
    transparent: true,
    side: THREE.DoubleSide,
    depthWrite: false,
    depthTest: false,
  });
}

/** White, with the weight of the mask as alpha. */
function gradientTexture(mask: Mask, along: 'across' | 'up'): THREE.CanvasTexture {
  const canvas = document.createElement('canvas');
  canvas.width = canvas.height = TEXTURE_PX;
  const ctx = canvas.getContext('2d');
  if (ctx) {
    // The texture shows the canvas upside down, so its bottom row is the start of the up axis.
    const paint =
      along === 'across'
        ? ctx.createLinearGradient(0, 0, TEXTURE_PX, 0)
        : ctx.createLinearGradient(0, TEXTURE_PX, 0, 0);
    const stops = 10;
    for (let i = 0; i <= stops; i++) {
      const share = i / stops;
      paint.addColorStop(share, `rgba(255,255,255,${maskFactorAt(mask, share) * MASK_ALPHA})`);
    }
    ctx.fillStyle = paint;
    ctx.fillRect(0, 0, TEXTURE_PX, TEXTURE_PX);
  }
  return new THREE.CanvasTexture(canvas);
}
