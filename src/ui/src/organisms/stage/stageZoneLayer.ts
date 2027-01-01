import * as THREE from 'three';
import { BOX_EDGES, boxCorners } from '../../lib/boxCorners';
import { maskFactor } from '../../lib/maskFactor';
import type { StagePoint } from '../../protocol/wireTypes';
import type { StageView } from '../../state/uiLayout';
import type { LensWeight } from './stageFixtureModel';
import { placeOnPixel } from './overlayPlace';
import { distanceToSegment, type ScreenPoint, type StageProjection } from './stageProjection';
import { token } from './stageRoom';
import { type StageZone, ZoneBoxModel } from './stageZoneBox';
import {
  facePoint,
  handlePoint,
  ZONE_FACES,
  ZONE_HANDLES,
  type ZoneFace,
  type ZoneGrip,
} from './zoneBoxGeometry';

/** The distance at which a press hits a handle or an edge of the box. */
const HANDLE_REACH_PX = 8;
const EDGE_REACH_PX = 5;
/**
 * A face whose normal points this much along the view has no handle, because a drag on the screen would
 * hardly move it.
 */
const FACE_ALONG_VIEW = 0.9;

/** The zone that `assign` shows: its box, its name and what the pointer meets. */
export class StageZoneLayer {
  private readonly host: HTMLElement;
  private readonly stage: THREE.Object3D;
  private readonly projection: StageProjection;
  private readonly label = document.createElement('div');
  private model: ZoneBoxModel | null = null;

  constructor(
    host: HTMLElement,
    tags: HTMLElement,
    stage: THREE.Object3D,
    projection: StageProjection,
  ) {
    this.host = host;
    this.stage = stage;
    this.projection = projection;
    this.label.className = 'stage3d-zone-label';
    this.label.hidden = true;
    tags.append(this.label);
  }

  /** With the box as a drag shapes it. */
  get zone(): StageZone | null {
    return this.model?.zone ?? null;
  }

  /** Builds the box anew only when it or the view has changed. */
  show(zone: StageZone | null, view: StageView) {
    const drawn = this.model;
    if (drawn?.view === view && JSON.stringify(drawn.zone) === JSON.stringify(zone)) return;
    drawn?.dispose();
    this.model = null;
    this.label.hidden = true;
    if (!zone) return;
    const { host } = this;
    const colors = { ink: token(host, '--ui-ink'), muted: token(host, '--ui-ink-muted') };
    this.model = new ZoneBoxModel(zone, view, colors, this.stage);
    this.label.textContent = zone.name;
    this.label.classList.toggle('is-selected', zone.selected);
  }

  /** The camera decides which faces have a handle in the perspective. */
  followCamera() {
    if (this.model?.view === 'perspective') this.model.showFaces(this.facesWithHandle());
  }

  /** Above the top left of the box as the camera sees it. */
  placeLabel() {
    const { label, zone, projection } = this;
    const spots = zone
      ? boxCorners(zone.box.from, zone.box.to).flatMap(
          (corner) => projection.stageToScreen(corner) ?? [],
        )
      : [];
    label.hidden = spots.length === 0;
    if (label.hidden) return;
    const left = Math.min(...spots.map((spot) => spot.x));
    const top = Math.min(...spots.map((spot) => spot.y));
    placeOnPixel(label, left, top - label.offsetHeight);
  }

  /** Null without a mask. */
  maskWeight(): LensWeight | null {
    const { zone } = this;
    if (!zone?.mask) return null;
    const { mask } = zone.mask;
    return (place) => maskFactor(mask, zone.box, place);
  }

  /** Null unless the zone is selected and can be sized. */
  gripAt(pointer: ScreenPoint): ZoneGrip | null {
    const { model, projection } = this;
    if (!model?.zone.editable || !model.zone.selected) return null;
    const { view } = model;
    const { box } = model.zone;
    const near = (point: StagePoint) => {
      const spot = projection.stageToScreen(point);
      return (
        spot &&
        Math.abs(spot.x - pointer.x) <= HANDLE_REACH_PX &&
        Math.abs(spot.y - pointer.y) <= HANDLE_REACH_PX
      );
    };
    if (view === 'perspective') {
      const face = this.facesWithHandle().find((item) => near(facePoint(box, item)));
      return face ? { kind: 'face', face } : null;
    }
    const handle = ZONE_HANDLES.find((item) => near(handlePoint(box, view, item)));
    return handle ? { kind: 'side', handle, view } : null;
  }

  /** Null unless the pointer is on an edge of the box. */
  zoneAt(pointer: ScreenPoint): StageZone | null {
    const { zone, projection } = this;
    if (!zone) return null;
    const corners = boxCorners(zone.box.from, zone.box.to).map((corner) =>
      projection.stageToScreen(corner),
    );
    const onEdge = BOX_EDGES.some(([a, b]) => {
      const p = corners[a];
      const q = corners[b];
      return p && q && distanceToSegment(pointer, p, q) <= EDGE_REACH_PX;
    });
    return onEdge ? zone : null;
  }

  /** Leaves out the faces along whose normal the camera looks. */
  private facesWithHandle(): ZoneFace[] {
    const { zone } = this;
    if (!zone) return [];
    const eye = this.projection.eye();
    return ZONE_FACES.filter((face) => {
      const { x, y, z } = facePoint(zone.box, face);
      const toEye = new THREE.Vector3(x, y, z).sub(eye).normalize();
      return Math.abs(toEye[face.coordinate]) < FACE_ALONG_VIEW;
    });
  }

  dispose() {
    this.model?.dispose();
    this.label.remove();
  }
}

export function gripCursor(grip: ZoneGrip): string {
  if (grip.kind === 'face') return 'move';
  const { across, up } = grip.handle;
  if (across === 0) return 'ns-resize';
  if (up === 0) return 'ew-resize';
  // The up coordinate runs up the screen.
  return across === up ? 'nesw-resize' : 'nwse-resize';
}
