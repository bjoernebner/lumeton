import * as THREE from 'three';
import { toRadians } from '../../lib/angles';
import { type AxisBox, type DrawnPart, goboImageOf, restBox } from '../../show/fixtureDrawing';
import { MOTION_HOME, panDegrees, tiltDegrees } from '../../lib/motionAngles';
import type { AxisDegrees, FixturePreview, LightPreview } from '../../protocol/wireTypes';
import type { LightFill } from '../../show/groupFill';
import { DARK_LEVEL, STROBE_HZ } from './beamLook';
import { type FixtureMaterials, GHOST_RADIUS_M } from './fixtureMaterials';
import type { StageBeams } from './stageBeams';
import type { StageBoxes } from './stageBoxes';
import { BEAM_HALF_ANGLE_DEG, type StageFixture } from './stageContent';
import type { PartPose } from './stageInteraction';
import type { LensEdge, StageLenses } from './stageLenses';

/** The smallest width of the area that the pointer hits. */
const MIN_HIT_M = 0.3;
/** Around the ghost of an untyped fixture. */
const GHOST_REACH_M = GHOST_RADIUS_M + 0.03;
const GHOST_BOX: AxisBox = {
  min: { x: -GHOST_REACH_M, y: -GHOST_REACH_M, z: -GHOST_REACH_M },
  max: { x: GHOST_REACH_M, y: GHOST_REACH_M, z: GHOST_REACH_M },
};
const NOT_BLINKING = -1;
/** At any distance from the camera. */
const LAMPLESS_SYMBOL_PX = 26;

type LamplessLook = LensEdge | 'held';

/** The engine turns a body about X first, then Y, then Z. */
function turn(object: THREE.Object3D, { x, y, z }: AxisDegrees) {
  // Three.js names the order of the matrix product.
  object.rotation.set(toRadians(x), toRadians(y), toRadians(z), 'ZYX');
}

const centerOf = (a: number, b: number) => (a + b) / 2;

export interface LightFrame {
  readonly stageFromWorld: THREE.Matrix4;
  readonly lenses: StageLenses;
  readonly beams: StageBeams;
  /** Since the last drawn light, by the clock of the UI. */
  elapsedS: number;
}

/** A part in `patch › type`, with its place at rest. */
export interface PartModel {
  readonly id: string;
  readonly node: DrawnPart;
  readonly object: THREE.Object3D;
}

const stageFromPart = new THREE.Matrix4();
const lensPlace = new THREE.Vector3();
const weightedFace = new THREE.Color();
/** A held lens with weight 0 in the mask still shows a little of the group color. */
const WEIGHT_FLOOR = 0.18;

/** The weight of a held lens in the mask of its group, 0 to 1, by its place on the stage. */
export type LensWeight = (place: THREE.Vector3) => number;
const stageFromBox = new THREE.Matrix4();
const faceColor = new THREE.Color();
const DARK = { r: 0, g: 0, b: 0 } as const;
const hitRay = new THREE.Ray();
const hitBox = new THREE.Box3();
const hitPoint = new THREE.Vector3();
const partFromWorld = new THREE.Matrix4();

/**
 * One fixture in the scene, drawn only as lenses, beams and a box. A fixture without lamps is a symbol that
 * faces the viewer and keeps its size on the screen. The part tree is a tree of nested groups: a part with
 * Motion pans about its Z and tilts about its X, and its lenses beam along its -Z. The box belongs to the
 * body and stands still while parts move. The groups only place what the stage draws, so their matrices are
 * updated when they move, not on every render.
 */
export class FixtureModel {
  readonly root = new THREE.Group();
  /** Invisible. */
  readonly hit: THREE.Mesh;
  /** At rest, in the axes of the body. */
  readonly box: AxisBox;
  /** In tree order. */
  readonly parts: readonly PartModel[];
  /**
   * The parts that a frame can pick one by one. Empty for a fixture with fewer than two lamps, which is
   * picked whole (as in `lampIdsOfType`).
   */
  readonly lamps: readonly PartModel[];
  /** Turned by the mounting. */
  readonly body = new THREE.Group();
  /** Turned by the motion in the Live preview. */
  private pan: THREE.Group | null = null;
  private tilt: THREE.Group | null = null;
  /** In preview order. The lens looks along -Z of the part. */
  private readonly lensParts: THREE.Object3D[] = [];
  /** In preview order; a picked lens has the strong edge. */
  private readonly lensPicked: boolean[] = [];
  pickedWhole = false;
  /** Each has a strong box of its own. */
  pickedParts: readonly PartModel[] = [];
  /** Between two blinks, from 0 to 1. */
  private readonly blinkPhases: number[] = [];
  /** For empty parts. */
  private readonly symbols: THREE.Sprite[] = [];
  /** Null for a fixture with lamps or without a type. */
  private readonly lampless: THREE.Sprite | null = null;
  private readonly shared: FixtureMaterials;

  fixture: StageFixture;

  constructor(fixture: StageFixture, shared: FixtureMaterials, stage: THREE.Object3D) {
    this.fixture = fixture;
    this.shared = shared;
    const { body } = this;
    const { drawing } = fixture;
    this.place(fixture);
    this.root.add(body);
    this.box = drawing?.box ?? GHOST_BOX;
    this.parts = drawing ? this.build(drawing.root, body, drawing.lens.emptySymbol) : [];
    if (!drawing) body.add(new THREE.Mesh(shared.ghostBall, shared.ghost));
    if (drawing?.lampless) {
      // Not shared, because each fixture has its own look.
      this.lampless = new THREE.Sprite(
        new THREE.SpriteMaterial({ map: shared.lamplessLine, transparent: true, depthTest: false }),
      );
      this.lampless.renderOrder = 1;
      this.root.add(this.lampless);
    }
    const lit = this.parts.filter((part) => part.node.lights.length > 0);
    this.lamps = lit.length >= 2 ? lit : [];

    this.hit = new THREE.Mesh(shared.unitBox, shared.hit);
    const { min, max } = this.box;
    this.hit.position.set(centerOf(min.x, max.x), centerOf(min.y, max.y), centerOf(min.z, max.z));
    this.hit.scale.set(
      Math.max(MIN_HIT_M, max.x - min.x),
      Math.max(MIN_HIT_M, max.y - min.y),
      Math.max(MIN_HIT_M, max.z - min.z),
    );
    body.add(this.hit);
    // Only a few matrices ever change, and whoever changes one updates it.
    this.root.traverse((object) => {
      object.updateMatrix();
      object.matrixAutoUpdate = false;
    });
    stage.add(this.root);
  }

  /**
   * In the axes of the parent. Returns the parts in tree order. The symbol of an empty part is `symbolM`
   * wide.
   */
  private build(node: DrawnPart, parent: THREE.Object3D, symbolM: number): PartModel[] {
    const group = new THREE.Group();
    group.position.set(node.offset.x, node.offset.y, node.offset.z);
    turn(group, node.rotation);
    parent.add(group);
    let content = group;
    if (node.moves) {
      this.pan = new THREE.Group();
      this.tilt = new THREE.Group();
      group.add(this.pan);
      this.pan.add(this.tilt);
      content = this.tilt;
    }
    for (const index of node.lights) this.lensParts[index] = content;
    if (node.empty) {
      const symbol = new THREE.Sprite(this.shared.symbol);
      symbol.scale.set(symbolM, symbolM, 1);
      content.add(symbol);
      this.symbols.push(symbol);
    }
    const below = node.parts.flatMap((part) => this.build(part, content, symbolM));
    return node.partId === null ? below : [{ id: node.partId, node, object: group }, ...below];
  }

  /** False when the model must be built anew. A new position or mounting does not count. */
  fits(fixture: StageFixture): boolean {
    const { id, body, drawing } = this.fixture;
    return fixture.id === id && fixture.body === body && fixture.drawing === drawing;
  }

  /** Only for a fixture that this model `fits`. */
  place(fixture: StageFixture) {
    this.fixture = fixture;
    this.root.position.set(fixture.x, fixture.y, fixture.z);
    this.root.updateMatrix();
    turn(this.body, {
      x: fixture.rotationXDeg,
      y: fixture.rotationYDeg,
      z: fixture.rotationZDeg,
    });
    this.body.updateMatrix();
  }

  /** None for null, which is the type itself. */
  part(id: string | null): PartModel | undefined {
    return this.parts.find((part) => part.id === id);
  }

  /** In the axes of the parent, while a gizmo drag holds the part. */
  posePart(part: PartModel, { offset, rotation }: PartPose) {
    part.object.position.set(offset.x, offset.y, offset.z);
    turn(part.object, rotation);
    part.object.updateMatrix();
  }

  /** A picked part also gives the strong edge to all lenses below it. */
  pick(whole: boolean, parts: readonly PartModel[]) {
    this.pickedWhole = whole;
    this.pickedParts = parts;
    const { lensPicked } = this;
    for (let i = 0; i < this.lensCount; i++) lensPicked[i] = whole;
    const mark = (node: DrawnPart) => {
      for (const index of node.lights) lensPicked[index] = true;
      for (const part of node.parts) mark(part);
    };
    for (const part of parts) mark(part.node);
  }

  /** Being picked wins over `fill`. */
  private edgeOf(index: number, fill: LensEdge = 'plain'): LensEdge {
    if (this.lensPicked[index]) return 'picked';
    return fill;
  }

  /** One per light. */
  get lensCount(): number {
    return this.lensParts.length;
  }

  get isLampless(): boolean {
    return this.lampless !== null;
  }

  /** Keeps its size on the screen. */
  sizeLampless(pixelsPerMeter: number) {
    const symbol = this.lampless;
    if (!symbol || pixelsPerMeter <= 0) return;
    const meters = LAMPLESS_SYMBOL_PX / pixelsPerMeter;
    if (symbol.scale.x === meters) return;
    symbol.scale.set(meters, meters, 1);
    symbol.updateMatrix();
  }

  /** With the same looks as the edge of a can, and filled when the open group holds the fixture. */
  private drawLampless(look: LamplessLook, groupColor?: THREE.Color) {
    const material = this.lampless?.material;
    if (!material) return;
    const edge = this.pickedWhole ? 'picked' : look;
    const held = look === 'held' && groupColor;
    material.map = held ? this.shared.lamplessFilled : this.shared.lamplessLine;
    if (held || (edge === 'fits' && groupColor)) material.color.copy(groupColor);
    else material.color.copy(this.shared.lamplessColors[edge === 'held' ? 'plain' : edge]);
  }

  /** In stage coordinates. */
  tagAnchor(target: THREE.Vector3): THREE.Vector3 {
    return target.set(this.fixture.x, this.fixture.y, this.fixture.z + 0.25);
  }

  /** In world space, on the face of the lens. */
  partTagAnchor(part: PartModel, target: THREE.Vector3): THREE.Vector3 {
    const length = part.node.lights.length > 0 ? (this.fixture.drawing?.lens.length ?? 0) : 0;
    return target.set(0, 0, -length / 2).applyMatrix4(part.object.matrixWorld);
  }

  showSymbols(shown: boolean) {
    for (const symbol of this.symbols) symbol.visible = shown;
  }

  /** The caller must update the world matrices afterwards. */
  applyMotion(preview: FixturePreview | undefined) {
    if (!this.pan || !this.tilt) return;
    this.pan.rotation.z = toRadians(panDegrees(preview?.pan ?? MOTION_HOME.pan));
    this.tilt.rotation.x = toRadians(tiltDegrees(preview?.tilt ?? MOTION_HOME.tilt));
    this.pan.updateMatrix();
    this.tilt.updateMatrix();
  }

  /** True while a lens blinks. The world matrices must be up to date. */
  drawLight(preview: FixturePreview | undefined, frame: LightFrame): boolean {
    const lens = this.fixture.drawing?.lens;
    if (!lens) return false;
    this.drawLampless('plain');
    const lights = preview?.lights;
    const halfAngle = BEAM_HALF_ANGLE_DEG[this.fixture.body];
    let blinks = false;
    for (let i = 0; i < this.lensCount; i++) {
      this.placeLens(i, frame.stageFromWorld);
      let light = lights?.[i];
      const hz = light && blinkHz(light);
      if (hz === undefined) {
        this.blinkPhases[i] = NOT_BLINKING;
      } else {
        blinks = true;
        if (!this.advanceBlink(i, hz * frame.elapsedS)) light = undefined;
      }
      frame.lenses.add(
        stageFromPart,
        lens,
        frame.lenses.bodyColor,
        setLensLight(faceColor, light, frame.lenses.unlitColor),
        this.edgeOf(i),
      );
      const goboImage = this.fixture.drawing && goboImageOf(this.fixture.drawing, light?.gobo);
      frame.beams.add(stageFromPart, lens, halfAngle, light, goboImage);
    }
    return blinks;
  }

  /**
   * Returns whether the light is bright. Each light keeps its phase, so a strobe that changes its speed does
   * not jump.
   */
  private advanceBlink(index: number, blinks: number): boolean {
    const before = this.blinkPhases[index] ?? NOT_BLINKING;
    const phase = before === NOT_BLINKING ? 0 : (before + blinks) % 1;
    this.blinkPhases[index] = phase;
    return phase < 0.5;
  }

  /**
   * The cans in `assign`, without light. A held one is filled with the group color. Else the edge shows
   * whether the group could hold it (group color) or not (Print Line).
   */
  drawFill(
    states: readonly LightFill[] | undefined,
    groupColor: THREE.Color,
    lenses: StageLenses,
    stageFromWorld: THREE.Matrix4,
    weightAt: LensWeight | null,
  ) {
    const lens = this.fixture.drawing?.lens;
    if (!lens) return;
    // It has one state, like a fixture with one lamp.
    const whole = states?.[0] ?? 'unfit';
    this.drawLampless(
      whole === 'held' ? 'held' : whole === 'missing' ? 'fits' : 'unfit',
      groupColor,
    );
    for (let i = 0; i < this.lensCount; i++) {
      const state = states?.[i] ?? 'unfit';
      const held = state === 'held';
      this.placeLens(i, stageFromWorld);
      let face = held ? groupColor : lenses.unlitColor;
      if (held && weightAt) {
        lensPlace.setFromMatrixPosition(stageFromPart);
        // With a mask, the fill shows the weight at the place of each lens.
        const shown = WEIGHT_FLOOR + (1 - WEIGHT_FLOOR) * weightAt(lensPlace);
        face = weightedFace.copy(lenses.unlitColor).lerp(groupColor, shown);
      }
      lenses.add(
        stageFromPart,
        lens,
        held ? groupColor : lenses.bodyColor,
        face,
        this.edgeOf(i, state === 'unfit' ? 'unfit' : state === 'missing' ? 'fits' : 'plain'),
      );
    }
  }

  /** All lenses bright, without beams. */
  drawBright(face: THREE.Color, lenses: StageLenses, stageFromWorld: THREE.Matrix4) {
    const lens = this.fixture.drawing?.lens;
    if (!lens) return;
    this.drawLampless('picked');
    for (let i = 0; i < this.lensParts.length; i++) {
      this.placeLens(i, stageFromWorld);
      lenses.add(stageFromPart, lens, lenses.bodyColor, face, this.edgeOf(i));
    }
  }

  private placeLens(index: number, stageFromWorld: THREE.Matrix4) {
    const part = this.lensParts[index] ?? this.body;
    stageFromPart.multiplyMatrices(stageFromWorld, part.matrixWorld);
  }

  drawBox(strong: boolean, boxes: StageBoxes, stageFromWorld: THREE.Matrix4) {
    stageFromBox.multiplyMatrices(stageFromWorld, this.body.matrixWorld);
    boxes.add(stageFromBox, this.box, strong, true);
  }

  /** With everything below the part, in the axes of the part. */
  partBox(part: PartModel): AxisBox {
    const lens = this.fixture.drawing?.lens;
    // Only a fixture with a type has parts.
    return lens ? restBox(part.node, lens) : this.box;
  }

  drawPartBox(part: PartModel, boxes: StageBoxes, stageFromWorld: THREE.Matrix4) {
    stageFromBox.multiplyMatrices(stageFromWorld, part.object.matrixWorld);
    boxes.add(stageFromBox, this.partBox(part), true, false);
  }

  /** The nearest part whose can or symbol the ray meets. */
  partHitBy(ray: THREE.Ray): PartModel | null {
    const lens = this.fixture.drawing?.lens;
    let found: PartModel | null = null;
    let nearest = Infinity;
    for (const part of this.parts) {
      const lit = part.node.lights.length > 0 && lens;
      const symbol = lens?.emptySymbol ?? 0;
      const width = lit ? lens.diameter : symbol;
      const length = lit ? lens.length : symbol;
      hitBox.min.set(-width / 2, -width / 2, -length / 2);
      hitBox.max.set(width / 2, width / 2, length / 2);
      partFromWorld.copy(part.object.matrixWorld).invert();
      if (!hitRay.copy(ray).applyMatrix4(partFromWorld).intersectBox(hitBox, hitPoint)) continue;
      const distance = hitRay.origin.distanceTo(hitPoint);
      if (distance >= nearest) continue;
      nearest = distance;
      found = part;
    }
    return found;
  }

  dispose() {
    this.lampless?.material.dispose();
    this.root.removeFromParent();
  }
}

/** Undefined for a dark light, which does not blink. */
function blinkHz({ color, strobe }: LightPreview): number | undefined {
  if (strobe === undefined || Math.max(color.r, color.g, color.b) <= DARK_LEVEL) return undefined;
  return THREE.MathUtils.lerp(STROBE_HZ.slow, STROBE_HZ.fast, strobe);
}

/** The darker the light, the more of the unlit face shows. A full light has its pure color. */
function setLensLight(
  target: THREE.Color,
  light: LightPreview | undefined,
  unlit: THREE.Color,
): THREE.Color {
  const { r, g, b } = light?.color ?? DARK;
  const glass = 1 - THREE.MathUtils.clamp(Math.max(r, g, b), 0, 1);
  target.setRGB(r, g, b, THREE.SRGBColorSpace);
  target.r += glass * unlit.r;
  target.g += glass * unlit.g;
  target.b += glass * unlit.b;
  return target;
}
