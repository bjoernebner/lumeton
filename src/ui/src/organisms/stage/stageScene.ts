import * as THREE from 'three';
import { holdsCommandKey } from '../../lib/commandKey';
import { boxCorners } from '../../lib/boxCorners';
import { passedDragThreshold } from '../../lib/dragThreshold';
import type { FixturePreview, StagePoint } from '../../protocol/wireTypes';
import type { AxisBox } from '../../show/fixtureDrawing';
import {
  pickedFixture,
  pickedPartIds,
  pickedWhole,
  wholeFixtureIdsIn,
  type Picked,
} from '../../show/lampPick';
import { heldInStage, stageReach } from '../../show/stageBounds';
import { lockStopsDrag } from '../../state/lock';
import type { StageOverlays, StageView } from '../../state/uiLayout';
import { AudienceTag } from './audienceTag';
import { clickOrCarry } from './clickOrCarry';
import { fixtureDrag } from './fixtureDrag';
import { samePose, snapToGrid } from './fixtureFormation';
import { FixtureMaterials } from './fixtureMaterials';
import { fixturesOnGizmo, gizmoDrag, type GizmoLoad, partOnGizmo } from './gizmoDrag';
import { gizmoOnFixtures, gizmoOnPart } from './gizmoPose';
import { PickFrame } from './pickFrame';
import { StageAxes } from './stageAxes';
import { StageBeams } from './stageBeams';
import { CLAMP_HEIGHT_M, StageBoxes } from './stageBoxes';
import { StageCamera, type StageCameraPose } from './stageCamera';
import type { StageContent, StageFixture } from './stageContent';
import type { StageDraft, StageDrag } from './stageDrag';
import { FixtureModel, type LightFrame, type PartModel } from './stageFixtureModel';
import {
  type GizmoHandle,
  type GizmoPose,
  gizmoReachPx,
  sameHandle,
  StageGizmo,
} from './stageGizmo';
import { fixtureAt, lampsInFrame, partAt } from './stageHits';
import type { PartPose, StageFill, StageInteraction, StageSelection } from './stageInteraction';
import { StageLenses } from './stageLenses';
import { StageLightPicture } from './stageLightPicture';
import { type ScreenPoint, StageProjection } from './stageProjection';
import { type StageSides, StageRoom, token } from './stageRoom';
import { type FixtureName, type PartName, StageTags } from './stageTags';
import type { StageZone } from './stageZoneBox';
import { gripCursor, StageZoneLayer } from './stageZoneLayer';
import { zoneBoxDrag } from './zoneBoxDrag';

/** Owned by React. */
export interface StageSceneElements {
  readonly host: HTMLElement;
  readonly tags: HTMLElement;
  /** The keys in the corner, which no name may cover. Null on a stage without keys. */
  readonly keys: HTMLElement | null;
}

/** Between the gizmo and the name above it. */
const TAG_OVER_GIZMO_PX = 6;
/** Farther from the camera than any stage reaches. */
const BEYOND_STAGE_M = 10_000;

/** The pointer belongs to the stage until it is let go. */
interface HeldDrag {
  readonly drag: StageDrag;
  /** The held handle of the gizmo. */
  readonly handle?: GizmoHandle;
  /** When the press was let go without a drag. */
  readonly onClick?: () => void;
  readonly cursorAfter: string;
  readonly pressedAt: ScreenPoint;
  /** The press has become a drag. */
  moved: boolean;
}

const scratch = new THREE.Vector3();

/**
 * The 3D stage in Three.js without React, so live light never renders a component. It draws only when
 * something has changed.
 */
export class StageScene {
  private readonly renderer: THREE.WebGLRenderer;
  private readonly lightPicture: StageLightPicture;
  private readonly scene = new THREE.Scene();
  /** In stage coordinates. */
  private readonly stage = new THREE.Group();
  private readonly room: StageRoom;
  private readonly camera: StageCamera;
  /** Null on a stage to watch. */
  private readonly axes: StageAxes | null;
  private readonly tags: StageTags;
  private readonly gizmo: StageGizmo;
  private readonly pickFrame: PickFrame;
  private readonly materials: FixtureMaterials;
  private readonly lenses: StageLenses;
  private readonly beams: StageBeams;
  private readonly boxes: StageBoxes;
  private readonly projection: StageProjection;
  private readonly resize: ResizeObserver;
  private content: StageContent;
  private fixtures: FixtureModel[] = [];
  private readonly previews = new Map<string, FixturePreview>();
  private readonly lightFrame: LightFrame;
  private lightDrawnAt = 0;
  /** While a fixture strobes, every screen frame draws the light again. */
  private blinking = false;
  private selection: StageSelection = {
    fixtureId: null,
    lamps: [],
    partId: null,
    markedFixtureIds: new Set(),
  };
  private overlays: StageOverlays = { names: false, outlines: true };
  /** A fixture, or a part while parts are picked. */
  private hoveredId: string | null = null;
  private readonly interaction: StageInteraction;
  private fill: StageFill | null = null;
  private readonly groupColor = new THREE.Color();
  /** The face of a lens while a type is edited. */
  private readonly bright: THREE.Color;
  /** A press that is a click, or a menu with the right button, unless it becomes a drag. */
  private press: { readonly x: number; readonly y: number; readonly button: number } | null = null;
  /** Ends `clickOrCarry` for a press on a fixture in `fillGroup`. */
  private forgetPress: (() => void) | null = null;
  private held: HeldDrag | null = null;
  /** Drawn until the engine publishes the show with the change. */
  private draft: StageDraft | null = null;
  /** With the box as the show keeps it. `zoneLayer` draws it. */
  private zone: StageZone | null = null;
  private readonly zoneLayer: StageZoneLayer;
  private readonly audienceTag: AudienceTag | null;
  private hoveredHandle: GizmoHandle | null = null;
  /** The fixture type the camera was aimed at, with its size at that time. */
  private aimedBody: (StageSides & { readonly id: string }) | null = null;
  private frame = 0;
  /** The time of the last drawn frame, so the scene is drawn at most once per screen frame. */
  private renderedAt: CSSNumberish | null = null;

  /** Null without WebGL. */
  static create(
    elements: StageSceneElements,
    content: StageContent,
    interaction: StageInteraction,
  ): StageScene | null {
    let renderer: THREE.WebGLRenderer;
    try {
      renderer = new THREE.WebGLRenderer({ antialias: true });
    } catch {
      return null;
    }
    return new StageScene(renderer, elements, content, interaction);
  }

  private readonly elements: StageSceneElements;

  private get canvas(): HTMLCanvasElement {
    return this.renderer.domElement;
  }

  private constructor(
    renderer: THREE.WebGLRenderer,
    elements: StageSceneElements,
    content: StageContent,
    interaction: StageInteraction,
  ) {
    const { host } = elements;
    this.renderer = renderer;
    this.elements = elements;
    this.interaction = interaction;
    renderer.setPixelRatio(window.devicePixelRatio);
    renderer.domElement.className = 'stage3d-canvas';
    host.prepend(renderer.domElement);
    const watches = interaction.kind === 'watch';
    // Neither the stage nor the camera controls get pointer events.
    if (watches) renderer.domElement.style.pointerEvents = 'none';
    // Added before the names of the fixtures, which lie over it.
    this.audienceTag = watches ? null : new AudienceTag(elements.tags);
    this.tags = new StageTags(elements.tags, elements.keys);
    this.axes = watches
      ? null
      : new StageAxes(
          elements.tags,
          interaction.kind === 'pickParts' ? 'fixtureType' : 'stage',
          (view) => interaction.pickView(view),
          () => this.showWhole(),
        );
    this.gizmo = new StageGizmo(elements.tags);
    this.pickFrame = new PickFrame(elements.tags);

    // The room is dark where one only watches the light of the show.
    const dark = watches || (interaction.kind === 'showLight' && interaction.playsShow);
    this.scene.background = new THREE.Color(
      token(host, dark ? '--ui-stage-dark' : '--ui-panel-deep'),
    );
    this.stage.rotation.x = -Math.PI / 2;
    this.scene.add(this.stage);
    // Scene and stage never move. Without this every object below them would compute its matrix again on each
    // render. The fixtures update theirs when they move.
    this.scene.matrixAutoUpdate = false;
    this.stage.updateMatrix();
    this.stage.matrixAutoUpdate = false;
    this.scene.updateMatrixWorld();
    this.lightPicture = new StageLightPicture(renderer, this.stage.quaternion);
    this.room = new StageRoom(this.stage, this.lightPicture, host, dark);
    // A gobo picture that has been read replaces the number, even if the light has not changed.
    this.beams = new StageBeams(this.lightPicture.stage, () => {
      this.drawLenses();
      this.invalidate();
    });
    this.camera = new StageCamera(host, renderer.domElement, this.invalidate);
    this.projection = new StageProjection(renderer.domElement, this.stage, this.camera);
    this.zoneLayer = new StageZoneLayer(host, elements.tags, this.stage, this.projection);
    const ink = token(host, '--ui-ink');
    const inkFaint = token(host, '--ui-ink-faint');
    this.materials = new FixtureMaterials({
      ghost: inkFaint,
      ink,
      plain: token(host, '--ui-ink-muted'),
      unfit: token(host, '--ui-print-line'),
    });
    this.lenses = new StageLenses(this.stage, this.lightPicture, {
      body: token(host, '--ui-panel-ground'),
      unlit: token(host, '--ui-panel-control'),
      edge: inkFaint,
      pickedEdge: ink,
      unfitEdge: token(host, '--ui-print-line'),
    });
    this.lightFrame = {
      stageFromWorld: this.projection.stageFromWorld,
      lenses: this.lenses,
      beams: this.beams,
      elapsedS: 0,
    };
    this.boxes = new StageBoxes(this.stage, ink);
    this.bright = new THREE.Color(ink);

    this.content = content;
    this.room.build(content);
    this.syncRig();
    if (interaction.kind === 'pickParts') this.aimAtBody();
    else this.camera.aimPerspective(content);

    // Capture runs before the camera controls, so a press on a fixture can take the drag from them.
    renderer.domElement.addEventListener('pointerdown', this.onPointerDown, { capture: true });
    renderer.domElement.addEventListener('pointerup', this.onPointerUp);
    renderer.domElement.addEventListener('pointermove', this.onPointerMove);
    renderer.domElement.addEventListener('pointerleave', this.onPointerLeave);
    renderer.domElement.addEventListener('dblclick', this.onDoubleClick);
    this.resize = new ResizeObserver(this.onResize);
    this.resize.observe(host);
    document.fonts.addEventListener('loadingdone', this.onFontsLoaded);
  }

  /** At the start of the app the names may have been measured before their font was loaded. */
  private readonly onFontsLoaded = () => {
    this.tags.forgetSizes();
    this.invalidate();
  };

  setContent(content: StageContent) {
    if (content === this.content) return;
    const sizeChanged =
      content.width !== this.content.width ||
      content.depth !== this.content.depth ||
      content.height !== this.content.height;
    this.content = content;
    // Another stage or another size is framed anew.
    if (sizeChanged) {
      this.room.build(content);
      if (this.camera.view !== 'perspective') this.setView(this.camera.view);
    }
    this.syncRig();
    if (this.interaction.kind === 'pickParts') this.aimAtBody();
    else if (sizeChanged) this.camera.aimPerspective(content);
    this.invalidate();
  }

  /**
   * Called when the engine has published the show with the change of a drag, or refused it. A drag that is
   * still running keeps its draft.
   */
  readonly endDraft = () => {
    const { draft } = this;
    if (this.held || !draft) return;
    this.draft = null;
    if (draft.kind === 'part') {
      // The model of an unchanged type is kept, so the part must go back to its own place.
      const model = this.fixtures[0];
      const part = model?.part(draft.partId);
      if (model && part) model.posePart(part, part.node);
    }
    if (draft.kind === 'zoneBox') this.syncZone();
    this.syncRig();
    this.invalidate();
  };

  setPreviews(previews: readonly FixturePreview[]) {
    this.previews.clear();
    for (const preview of previews) this.previews.set(preview.fixtureId, preview);
    this.drawLenses();
    this.renderInThisFrame();
  }

  setSelection(selection: StageSelection) {
    this.selection = selection;
    this.markPicked();
    this.drawLenses();
    this.drawBoxes();
    this.invalidate();
  }

  setFill(fill: StageFill) {
    this.fill = fill;
    if (fill.color) this.groupColor.set(fill.color);
    this.markPicked();
    this.drawLenses();
    this.drawBoxes();
    this.invalidate();
  }

  /** Null shows none. */
  setZone(zone: StageZone | null) {
    this.zone = zone;
    this.syncZone();
    this.drawLenses();
    this.invalidate();
  }

  setOverlays(overlays: StageOverlays) {
    this.overlays = overlays;
    this.drawBoxes();
    this.invalidate();
  }

  setView(view: StageView) {
    const { size, centerZ } = this.framing(view);
    this.camera.setView(view, size, centerZ);
    this.axes?.showView(view);
    // The handles and the plane of the mask depend on the view.
    this.syncZone();
    // The tip towards the front shows only from above.
    this.drawBoxes();
    this.invalidate();
  }

  /** The camera flies to the selection and turns about its middle. */
  frameSelection() {
    const around = new THREE.Box3();
    const hold = ({ min, max }: AxisBox, object: THREE.Object3D) => {
      for (const corner of boxCorners(min, max)) {
        around.expandByPoint(scratch.copy(corner).applyMatrix4(object.matrixWorld));
      }
    };
    const picks = this.pickedNow();
    for (const model of this.fixtures) {
      if (pickedWhole(picks, model.fixture.id)) hold(model.box, model.body);
      for (const part of this.pickedPartsOf(model)) hold(model.partBox(part), part.object);
    }
    if (around.isEmpty()) return;
    this.camera.frame(around.getBoundingSphere(new THREE.Sphere()));
    this.invalidate();
  }

  /** The camera flies back to the pose it opened with. */
  showWhole() {
    const { size, centerZ } = this.framing(this.camera.view);
    this.camera.showWhole(size, centerZ);
    this.invalidate();
  }

  /**
   * The place for a new fixture dropped at the pointer: at the top of the stage, above the point of the floor
   * or wall that the pointer shows. A straight view shows no place along its own axis, so there it is the
   * middle. Next to the stage the nearest place counts.
   */
  hangingPlaceAt(event: MouseEvent): StagePoint {
    const { view } = this.camera;
    const { x, y, z } = stageReach(this.content);
    const room = new THREE.Box3(
      new THREE.Vector3(x.min, y.min, z.min),
      new THREE.Vector3(x.max, y.max, z.max),
    );
    const ray = this.projection.stageRay(event);
    // Seen back from beyond the stage, the ray meets the far side of the room first.
    const back = new THREE.Ray(
      ray.at(BEYOND_STAGE_M, new THREE.Vector3()),
      ray.direction.clone().negate(),
    );
    const at =
      back.intersectBox(room, new THREE.Vector3()) ??
      ray.closestPointToPoint(room.getCenter(new THREE.Vector3()), new THREE.Vector3());
    return heldInStage(
      {
        x: view === 'side' ? 0 : snapToGrid(at.x, false),
        y: view === 'front' ? 0 : snapToGrid(at.y, false),
        z: z.max,
      },
      this.content,
    );
  }

  /** For the next big stage. */
  cameraPose(): StageCameraPose {
    return this.camera.pose(this.content);
  }

  /** Only if the pose was taken in the same view and on a stage of the same size. */
  standAt(pose: StageCameraPose) {
    this.camera.standAt(pose, this.content);
    this.invalidate();
  }

  dispose() {
    cancelAnimationFrame(this.frame);
    this.resize.disconnect();
    document.fonts.removeEventListener('loadingdone', this.onFontsLoaded);
    const { canvas } = this;
    canvas.removeEventListener('pointerdown', this.onPointerDown, { capture: true });
    canvas.removeEventListener('pointerup', this.onPointerUp);
    canvas.removeEventListener('pointermove', this.onPointerMove);
    canvas.removeEventListener('pointerleave', this.onPointerLeave);
    canvas.removeEventListener('dblclick', this.onDoubleClick);
    this.camera.dispose();
    for (const model of this.fixtures) model.dispose();
    this.tags.dispose();
    this.axes?.dispose();
    this.gizmo.dispose();
    this.pickFrame.dispose();
    this.zoneLayer.dispose();
    this.audienceTag?.dispose();
    this.room.clear();
    this.materials.dispose();
    this.lenses.dispose();
    this.beams.dispose();
    this.boxes.dispose();
    this.lightPicture.dispose();
    this.renderer.dispose();
    canvas.remove();
    this.forgetPress?.();
  }

  /**
   * From above the floor of the stage, from the front and the side half its height, or the body of a fixture
   * type alone.
   */
  private framing(view: StageView): { size: StageSides; centerZ: number } {
    const body = this.interaction.kind === 'pickParts' ? this.bodyFrame() : null;
    if (body) return body;
    const { content } = this;
    return { size: content, centerZ: view === 'top' ? 0 : content.height / 2 };
  }

  /** With the clamp. The type hangs on its own origin, so the farther end of each side counts. */
  private bodyFrame(): { size: StageSides; centerZ: number } | null {
    const model = this.fixtures[0];
    if (!model) return null;
    const { min, max } = model.box;
    return {
      size: {
        width: 2 * Math.max(-min.x, max.x),
        depth: 2 * Math.max(-min.y, max.y),
        height: max.z + CLAMP_HEIGHT_M - min.z,
      },
      centerZ: model.fixture.z + (min.z + max.z + CLAMP_HEIGHT_M) / 2,
    };
  }

  /**
   * The camera opens in front of a fixture type. It moves away when the type grows beyond the size it was
   * aimed at, and fits the type again when the canvas was resized. A straight view then frames it anew too.
   */
  private aimAtBody(resized = false) {
    const model = this.fixtures[0];
    const body = this.bodyFrame();
    if (!model || !body) return;
    const { width, depth, height } = body.size;
    const last = this.aimedBody;
    const opens = last?.id !== model.fixture.id;
    if (!opens && !resized && width <= last.width && depth <= last.depth && height <= last.height) {
      return;
    }
    this.aimedBody = { id: model.fixture.id, width, depth, height };
    this.camera.aimAtBody(body.size, body.centerZ, opens);
    const { view } = this.camera;
    if (view !== 'perspective') this.camera.setView(view, body.size, body.centerZ);
  }

  /** A fixture that only moved keeps its model; one that changed in another way is built anew. */
  private syncRig() {
    const models = new Map(this.fixtures.map((model) => [model.fixture.id, model]));
    this.fixtures = [];
    for (const fixture of this.shownFixtures()) {
      let model = models.get(fixture.id);
      if (model?.fits(fixture)) {
        models.delete(fixture.id);
        model.place(fixture);
      } else {
        model = new FixtureModel(fixture, this.materials, this.stage);
      }
      this.fixtures.push(model);
    }
    for (const model of models.values()) model.dispose();
    this.poseDraftPart();
    this.tags.sync(
      this.interaction.kind === 'pickParts'
        ? this.fixtures.flatMap((model) => model.parts.map((part) => part.id))
        : this.fixtures.map((model) => model.fixture.id),
    );
    const lensCount = this.fixtures.reduce((sum, model) => sum + model.lensCount, 0);
    this.lenses.reserve(lensCount);
    this.beams.reserve(lensCount);
    this.markPicked();
    this.drawLenses();
    this.drawBoxes();
  }

  /** Also in a model that was just built anew. */
  private poseDraftPart() {
    const { draft } = this;
    if (draft?.kind !== 'part') return;
    const model = this.fixtures[0];
    const part = model?.part(draft.partId);
    if (model && part) model.posePart(part, draft.pose);
  }

  /** With the fixtures of a drag where they are now. */
  private shownFixtures(): readonly StageFixture[] {
    const { draft, content } = this;
    if (draft?.kind !== 'fixtures') return content.fixtures;
    const poses = new Map(draft.placed.map(({ fixtureId, pose }) => [fixtureId, pose]));
    return content.fixtures.map((fixture) => {
      const pose = poses.get(fixture.id);
      return pose ? { ...fixture, ...pose } : fixture;
    });
  }

  /**
   * With the latest Live preview and beams, without light but with what the open group holds, or all bright
   * while a type is edited.
   */
  private drawLenses() {
    const { interaction, lenses, beams } = this;
    const { stageFromWorld } = this.projection;
    this.blinking = false;
    lenses.begin();
    beams.begin();
    if (interaction.kind !== 'fillGroup' && interaction.kind !== 'pickParts') {
      const { previews, lightFrame } = this;
      for (const model of this.fixtures) model.applyMotion(previews.get(model.fixture.id));
      this.scene.updateMatrixWorld();
      const now = performance.now();
      lightFrame.elapsedS = (now - this.lightDrawnAt) / 1000;
      this.lightDrawnAt = now;
      for (const model of this.fixtures) {
        if (model.drawLight(previews.get(model.fixture.id), lightFrame)) this.blinking = true;
      }
    } else {
      this.scene.updateMatrixWorld();
      const weightAt = this.zoneLayer.maskWeight();
      lenses.setFitsColor(this.groupColor);
      for (const model of this.fixtures) {
        if (interaction.kind === 'pickParts') {
          model.drawBright(this.bright, lenses, stageFromWorld);
        } else {
          const states = this.fill?.lights.get(model.fixture.id);
          model.drawFill(states, this.groupColor, lenses, stageFromWorld, weightAt);
        }
      }
    }
    lenses.end();
    beams.end();
  }

  /** With the box as a drag shapes it. */
  private syncZone() {
    const { zone, draft } = this;
    const isDragged = draft?.kind === 'zoneBox' && draft.zoneId === zone?.zoneId;
    const box = isDragged ? draft.box : zone?.box;
    this.zoneLayer.show(zone && box ? { ...zone, box } : null, this.camera.view);
  }

  /**
   * For the boxes and the edges of the cans: what is selected or marked, what is grabbed in `fillGroup`, or
   * the selected part of an edited type. A single lamp counts as a part.
   */
  private markPicked() {
    const { fixtureId, markedFixtureIds } = this.selection;
    const { interaction } = this;
    const edits = interaction.kind === 'pickParts';
    const picks = this.pickedNow();
    for (const model of this.fixtures) {
      const { id } = model.fixture;
      const parts = this.pickedPartsOf(model);
      const whole = edits
        ? id === fixtureId && parts.length === 0
        : pickedWhole(picks, id) || (interaction.kind !== 'fillGroup' && markedFixtureIds.has(id));
      model.pick(whole, parts);
    }
  }

  /** The selected part of a type, or the picked parts of a fixture. */
  private pickedPartsOf(model: FixtureModel): PartModel[] {
    const partIds =
      this.interaction.kind === 'pickParts'
        ? [this.selection.partId]
        : pickedPartIds(this.pickedNow(), model.fixture.id);
    return partIds.flatMap((partId) => model.part(partId) ?? []);
  }

  /**
   * A strong box always shows, the others only while outlines are on. The type being edited always has its
   * box, and only there do empty parts show their symbols.
   */
  private drawBoxes() {
    const { interaction, boxes } = this;
    const { stageFromWorld } = this.projection;
    const edits = interaction.kind === 'pickParts';
    boxes.frontTip = !edits && this.camera.view === 'top';
    const partBoxes = this.fixtures.reduce((sum, model) => sum + model.pickedParts.length, 0);
    boxes.begin(this.fixtures.length + partBoxes);
    for (const model of this.fixtures) {
      const strong = model.pickedWhole;
      const shown = this.overlays.outlines || strong || edits;
      model.showSymbols(edits);
      // A fixture without lamps has a symbol instead of a box.
      if (shown && !model.isLampless) model.drawBox(strong, boxes, stageFromWorld);
      for (const part of model.pickedParts) model.drawPartBox(part, boxes, stageFromWorld);
    }
    boxes.end();
  }

  /** What is grabbed in `fillGroup`, else the selection. */
  private pickedNow(): readonly Picked[] {
    return this.interaction.kind === 'fillGroup'
      ? (this.fill?.grabbed ?? [])
      : this.selection.lamps;
  }

  private readonly invalidate = () => {
    if (this.frame !== 0) return;
    this.frame = requestAnimationFrame(this.onFrame);
  };

  private readonly onFrame = () => {
    if (this.blinking) this.drawLenses();
    this.render();
  };

  /**
   * Live light arrives inside a screen frame and is drawn in that same frame, in step with the small preview.
   * A frame requested from inside one would only come with the next.
   */
  private renderInThisFrame() {
    // Already drawn in this screen frame, so the change waits for the next one.
    if (document.timeline.currentTime === this.renderedAt) {
      this.invalidate();
      return;
    }
    cancelAnimationFrame(this.frame);
    this.render();
  }

  private readonly render = () => {
    this.frame = 0;
    this.renderedAt = document.timeline.currentTime;
    // A glide or a flight moves the camera on with every frame.
    const moving = this.camera.tick(performance.now());
    const camera = this.camera.current;
    this.zoneLayer.followCamera();
    this.sizeLamplessSymbols(camera);
    this.renderer.render(this.scene, camera);
    if (this.beams.lit) this.lightPicture.render(camera);
    const pose = this.gizmoPose();
    // The name goes above the handles of the gizmo, so it does not cover them.
    const overGizmo = pose && this.projection.toScreen(pose.center);
    const nameOverGizmo = overGizmo && {
      x: overGizmo.x,
      y: overGizmo.y - gizmoReachPx(pose) - TAG_OVER_GIZMO_PX,
    };
    if (this.interaction.kind === 'pickParts') {
      this.axes?.draw(camera, this.fixtures[0]?.body.matrixWorld ?? this.stage.matrixWorld);
      this.placePartTags(nameOverGizmo);
    } else {
      this.axes?.draw(camera, this.stage.matrixWorld);
      this.placeFixtureTags(nameOverGizmo);
      this.zoneLayer.placeLabel();
      this.audienceTag?.place(this.content.depth, this.projection);
    }
    this.gizmo.draw(
      pose,
      this.projection,
      this.held?.handle ?? this.hoveredHandle,
      this.held?.handle !== undefined,
    );
    // A strobe blinks even if no new live light arrives.
    if (this.blinking || moving) this.invalidate();
  };

  /** They keep their size on the screen under this camera. */
  private sizeLamplessSymbols(camera: THREE.Camera) {
    if (!this.fixtures.some((model) => model.isLampless)) return;
    // The camera may have moved since the last draw.
    camera.updateMatrixWorld();
    for (const model of this.fixtures) {
      if (!model.isLampless) continue;
      model.sizeLampless(
        this.projection.pixelsPerMeterAt(scratch.setFromMatrixPosition(model.root.matrixWorld)),
      );
    }
  }

  /** On the whole fixtures picked in `patch`, or on the selected part in `patch › type`. */
  private gizmoPose(): GizmoPose | null {
    const { interaction, projection } = this;
    const { view } = this.camera;
    if (interaction.kind === 'moveFixtures') {
      const picks = this.pickedNow();
      const picked = this.fixtures.filter((model) => pickedWhole(picks, model.fixture.id));
      return gizmoOnFixtures(picked, this.stage, view, projection);
    }
    if (interaction.kind !== 'pickParts' || !interaction.placePart) return null;
    const model = this.fixtures[0];
    const part = model?.part(this.selection.partId);
    return model && part ? gizmoOnPart(part, model.partBox(part), view, projection) : null;
  }

  /**
   * For the hovered, selected and marked fixtures, or for all. With `overGizmo` the selected one's name
   * stands above the gizmo.
   */
  private placeFixtureTags(overGizmo: ScreenPoint | null) {
    const { fixtureId, markedFixtureIds } = this.selection;
    const names: FixtureName[] = [];
    for (const model of this.fixtures) {
      const { id, label, number } = model.fixture;
      const named =
        id === fixtureId ||
        id === this.hoveredId ||
        markedFixtureIds.has(id) ||
        this.selection.lamps.some((pick) => pick.fixtureId === id);
      const at =
        id === fixtureId && overGizmo
          ? overGizmo
          : named || this.overlays.names
            ? this.projection.stageToScreen(model.tagAnchor(scratch))
            : null;
      if (at) names.push({ id, label, number, at, quiet: !named });
      else this.tags.hide(id);
    }
    this.tags.showFixtureNames(names);
  }

  /** With `overGizmo` the selected one's name stands above the gizmo. */
  private placePartTags(overGizmo: ScreenPoint | null) {
    const { projection } = this;
    const { partId } = this.selection;
    const names = this.fixtures.flatMap((model) =>
      model.parts.map((part): PartName => {
        const { id, node, object } = part;
        const lensPx =
          node.lights.length > 0
            ? (model.fixture.drawing?.lens.diameter ?? 0) *
              projection.pixelsPerMeterAt(object.getWorldPosition(scratch))
            : 0;
        return {
          id,
          name: node.name,
          sameNameIndex: node.sameNameIndex,
          lensPx,
          at: projection.toScreen(model.partTagAnchor(part, scratch)),
          overGizmo: id === partId ? overGizmo : null,
          whole: id === partId || id === this.hoveredId,
        };
      }),
    );
    this.tags.showPartNames(names);
  }

  /** A fixture, or a part while parts are picked. */
  private pick(event: MouseEvent): string | null {
    if (this.interaction.kind !== 'pickParts') {
      return fixtureAt(this.fixtures, this.projection, event);
    }
    const [model] = this.fixtures;
    return model ? partAt(model, this.projection, event) : null;
  }

  /**
   * In `fillGroup` a press grabs the fixture, or carries what is grabbed once the pointer moves. In a
   * straight view of `patch` it starts moving: a fixture picked whole takes all others picked whole along,
   * any other is selected and moved alone. With Ctrl, and everywhere else, the press waits for the click.
   */
  private pressFixture(event: PointerEvent, fixtureId: string, toggles: boolean) {
    const { interaction } = this;
    if (interaction.kind === 'fillGroup') {
      this.press = null;
      this.forgetPress?.();
      this.forgetPress = clickOrCarry(event, {
        onClick: () => this.clickFixture(fixtureId, toggles),
        onCarry: () => interaction.carryFixture(fixtureId),
      });
      return;
    }
    const { view } = this.camera;
    if (interaction.kind !== 'moveFixtures' || toggles || view === 'perspective') return;
    const model = this.fixtures.find((item) => item.fixture.id === fixtureId);
    const picks = this.selection.lamps;
    const carriedIds = pickedWhole(picks, fixtureId) ? wholeFixtureIdsIn(picks) : [fixtureId];
    const drag = model && fixtureDrag(event, model.fixture, carriedIds, view, this.projection);
    if (!drag) return;
    const select = () => interaction.selectFixture(fixtureId);
    // Several picked fixtures stay picked while they are moved. A click selects this one alone.
    const several = carriedIds.length > 1;
    this.holdDrag(event, { drag, cursorAfter: 'grab', onClick: several ? select : undefined });
    this.canvas.style.cursor = 'grabbing';
    if (!several) select();
  }

  /** With Ctrl the fixture is added, or taken out when it was picked. */
  private clickFixture(fixtureId: string, toggles: boolean) {
    const { interaction } = this;
    if (toggles) {
      this.pickLamps([pickedFixture(fixtureId)], toggles);
      return;
    }
    switch (interaction.kind) {
      case 'fillGroup':
        interaction.pickLamps([pickedFixture(fixtureId)], toggles);
        break;
      case 'showLight':
        interaction.pickFixture(fixtureId);
        break;
      case 'moveFixtures':
        interaction.selectFixture(fixtureId);
        break;
      case 'pickParts':
      case 'watch':
        break;
    }
  }

  private pickLamps(reached: readonly Picked[], toggles: boolean) {
    const { interaction } = this;
    if (interaction.kind === 'pickParts' || interaction.kind === 'watch') return;
    interaction.pickLamps(reached, toggles);
  }

  /**
   * With Ctrl the lamps are added, or taken out when all of them were picked. A click on free stage clears
   * the pick, with Ctrl it changes nothing.
   */
  private endFrame(event: PointerEvent) {
    const frame = this.pickFrame.end();
    this.canvas.releasePointerCapture(event.pointerId);
    if (!frame) return;
    const { box, toggles } = frame;
    const { interaction } = this;
    const zone = box ? null : this.zoneLayer.zoneAt(this.projection.pixelAt(event));
    if (zone && interaction.kind === 'fillGroup') {
      interaction.selectZone(zone.zoneId);
      return;
    }
    const reached = box ? lampsInFrame(this.fixtures, this.projection, box) : [];
    if (box || !toggles) this.pickLamps(reached, toggles);
  }

  /**
   * The left button belongs to the stage, the others to the camera. A press on a gizmo handle holds it, a
   * press on a fixture goes to `pressFixture`, and anywhere else it starts a frame. While a type is edited a
   * press only waits for the click on a part.
   */
  private readonly onPointerDown = (event: PointerEvent) => {
    this.camera.pressed(event);
    this.press = { x: event.clientX, y: event.clientY, button: event.button };
    if (event.button !== 0) return;
    // The camera never gets the left button.
    event.stopImmediatePropagation();
    const { interaction } = this;
    if (interaction.kind !== 'fillGroup') {
      const handle = this.gizmo.handleAt(this.projection.pixelAt(event));
      if (handle && this.pressGizmo(event, handle)) return;
    }
    if (interaction.kind === 'pickParts') return;
    // The handles of a selected zone lie over everything, so they win the press.
    const { zone } = this.zoneLayer;
    const grip = this.zoneLayer.gripAt(this.projection.pixelAt(event));
    if (zone?.zoneId && grip) {
      const cursorAfter = this.canvas.style.cursor;
      const drag = zoneBoxDrag(grip, zone.zoneId, zone.box, this.projection);
      this.holdDrag(event, { drag, cursorAfter });
      return;
    }
    const toggles = holdsCommandKey(event);
    const fixtureId = this.pick(event);
    if (fixtureId) {
      this.pressFixture(event, fixtureId, toggles);
      return;
    }
    this.press = null;
    this.pickFrame.begin(this.projection.pixelAt(event), toggles);
    this.canvas.setPointerCapture(event.pointerId);
  };

  /** False when the gizmo cannot be held. */
  private pressGizmo(event: PointerEvent, handle: GizmoHandle): boolean {
    const pose = this.gizmoPose();
    const load = pose && this.gizmoLoad(pose);
    const drag = load && gizmoDrag(event, handle, pose, load, this.projection);
    if (!drag) return false;
    this.holdDrag(event, { drag, handle, cursorAfter: '' });
    this.canvas.style.cursor = 'grabbing';
    this.invalidate();
    return true;
  }

  /** As the engine keeps it, without a draft. */
  private gizmoLoad(pose: GizmoPose): GizmoLoad | null {
    if (this.interaction.kind === 'pickParts') {
      const part = this.fixtures[0]?.part(this.selection.partId);
      return part ? partOnGizmo(part.id, part.node) : null;
    }
    const picks = this.pickedNow();
    const [first, ...others] = this.content.fixtures.filter((item) => pickedWhole(picks, item.id));
    if (!first) return null;
    return fixturesOnGizmo([first, ...others], this.projection.toStage(pose.center));
  }

  /** A straight view stands still during the drag. */
  private holdDrag(event: PointerEvent, held: Omit<HeldDrag, 'pressedAt' | 'moved'>) {
    this.held = { ...held, pressedAt: { x: event.clientX, y: event.clientY }, moved: false };
    this.press = null;
    this.camera.holdStraight(true);
    this.canvas.setPointerCapture(event.pointerId);
  }

  private moveDrag(event: PointerEvent, held: HeldDrag) {
    if (!held.moved) {
      const { x, y } = held.pressedAt;
      if (!passedDragThreshold(event.clientX - x, event.clientY - y)) return;
      // While locked, nothing starts to move.
      if (lockStopsDrag()) {
        this.releaseDrag(event, held);
        return;
      }
      held.moved = true;
    }
    const draft = held.drag.draftAt(event, this.content);
    if (draft) this.showDraft(draft);
  }

  private releaseDrag(event: PointerEvent, held: HeldDrag) {
    this.held = null;
    this.canvas.releasePointerCapture(event.pointerId);
    this.canvas.style.cursor = held.cursorAfter;
    this.camera.holdStraight(false);
  }

  private endDrag(event: PointerEvent, held: HeldDrag) {
    this.releaseDrag(event, held);
    this.invalidate();
    if (held.moved) this.putDraft();
    else held.onClick?.();
  }

  private showDraft(draft: StageDraft) {
    if (JSON.stringify(draft) === JSON.stringify(this.draft)) return;
    this.draft = draft;
    if (draft.kind === 'zoneBox') this.syncZone();
    if (draft.kind === 'part') this.poseDraftPart();
    if (draft.kind === 'fixtures') {
      for (const { fixtureId, pose } of draft.placed) {
        const model = this.fixtures.find((item) => item.fixture.id === fixtureId);
        model?.place({ ...model.fixture, ...pose });
      }
    }
    this.drawLenses();
    this.drawBoxes();
    this.invalidate();
  }

  /** One put, so a drag is one undo step. */
  private putDraft() {
    const { draft, interaction } = this;
    if (draft?.kind === 'fixtures' && interaction.kind === 'moveFixtures') {
      const before = new Map(this.content.fixtures.map((fixture) => [fixture.id, fixture]));
      const placed = draft.placed.filter(({ fixtureId, pose }) => {
        const fixture = before.get(fixtureId);
        return fixture && !samePose(pose, fixture);
      });
      if (placed.length > 0) {
        interaction.placeFixtures(placed, this.endDraft);
        return;
      }
    }
    if (draft?.kind === 'part' && interaction.kind === 'pickParts' && interaction.placePart) {
      const model = this.fixtures[0];
      const part = model?.part(draft.partId);
      if (model && part && !samePartPose(draft.pose, part.node)) {
        interaction.placePart(model.fixture.id, part.id, draft.pose, this.endDraft);
        return;
      }
    }
    if (draft?.kind === 'zoneBox' && interaction.kind === 'fillGroup') {
      if (JSON.stringify(draft.box) !== JSON.stringify(draft.grabbed)) {
        interaction.placeZoneBox(draft.zoneId, draft.box, this.endDraft);
        return;
      }
    }
    this.endDraft();
  }

  private readonly onPointerUp = (event: PointerEvent) => {
    if (this.held) {
      this.endDrag(event, this.held);
      return;
    }
    if (this.pickFrame.isHeld) {
      this.endFrame(event);
      return;
    }
    const { press } = this;
    this.press = null;
    if (!press || event.button !== press.button) return;
    // A drag with the right button only moved the camera.
    if (passedDragThreshold(event.clientX - press.x, event.clientY - press.y)) return;
    if (press.button === 0) this.clickAt(event);
    if (press.button === 2) this.openMenuAt(event);
  };

  /** A click on free stage does not come here but to `endFrame`. */
  private clickAt(event: PointerEvent) {
    const { interaction } = this;
    const id = this.pick(event);
    if (interaction.kind === 'pickParts') {
      const model = this.fixtures[0];
      if (model) interaction.selectPart(model.fixture.id, id);
    } else if (id) this.clickFixture(id, holdsCommandKey(event));
  }

  /**
   * In `showLight` and `fillGroup` the menu of the fixture under the pointer; in `fillGroup` also that of the
   * zone on an edge of its box.
   */
  private openMenuAt(event: PointerEvent) {
    const { interaction } = this;
    if (interaction.kind !== 'showLight' && interaction.kind !== 'fillGroup') return;
    const at = { x: event.clientX, y: event.clientY };
    const id = this.pick(event);
    if (id) {
      interaction.openFixtureMenu(id, at);
      return;
    }
    const zone = this.zoneLayer.zoneAt(this.projection.pixelAt(event));
    if (zone && interaction.kind === 'fillGroup') interaction.openZoneMenu(zone.zoneId, at);
  }

  private readonly onDoubleClick = (event: MouseEvent) => {
    if (this.interaction.kind !== 'moveFixtures') return;
    const id = this.pick(event);
    if (id) this.interaction.openFixtureType(id);
  };

  private readonly onPointerMove = (event: PointerEvent) => {
    if (this.held) {
      this.moveDrag(event, this.held);
      return;
    }
    if (this.pickFrame.isHeld) {
      this.pickFrame.moveTo(this.projection.pixelAt(event));
      return;
    }
    if (event.buttons !== 0) return;
    const handle =
      this.interaction.kind === 'fillGroup'
        ? null
        : this.gizmo.handleAt(this.projection.pixelAt(event));
    const id = this.pick(event);
    this.canvas.style.cursor = handle ? 'grab' : this.cursorOver(event, id);
    if (id === this.hoveredId && sameHandle(handle, this.hoveredHandle)) return;
    this.hoveredId = id;
    this.hoveredHandle = handle;
    this.invalidate();
  };

  /** Shows what a press here would do. */
  private cursorOver(event: MouseEvent, fixtureId: string | null): string {
    if (this.interaction.kind !== 'fillGroup') {
      if (!fixtureId) return '';
      return this.camera.view === 'perspective' || this.interaction.kind === 'showLight'
        ? 'pointer'
        : 'grab';
    }
    if (fixtureId) return 'grab';
    const pointer = this.projection.pixelAt(event);
    const grip = this.zoneLayer.gripAt(pointer);
    if (grip) return gripCursor(grip);
    return this.zoneLayer.zoneAt(pointer) ? 'pointer' : '';
  }

  private readonly onPointerLeave = () => {
    if (this.hoveredId === null && this.hoveredHandle === null) return;
    this.hoveredId = null;
    this.hoveredHandle = null;
    this.invalidate();
  };

  private readonly onResize = () => {
    const { clientWidth, clientHeight } = this.elements.host;
    if (clientWidth === 0 || clientHeight === 0) return;
    this.renderer.setSize(clientWidth, clientHeight, false);
    this.lenses.setViewSize(clientWidth, clientHeight);
    this.beams.setViewSize(clientWidth, clientHeight);
    this.camera.fit(this.framing(this.camera.view).size);
    if (this.interaction.kind === 'pickParts') this.aimAtBody(true);
    // A new size empties the canvas. The observer runs after layout and before paint, so drawing now fills it
    // in this very frame. A requested frame would leave it blank until the next one, which flickers while a
    // divider or the window is dragged.
    cancelAnimationFrame(this.frame);
    this.render();
  };
}

function samePartPose(a: PartPose, b: PartPose): boolean {
  return JSON.stringify([a.offset, a.rotation]) === JSON.stringify([b.offset, b.rotation]);
}
