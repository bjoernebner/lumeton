import * as THREE from 'three';
import { OrbitControls } from 'three/addons/controls/OrbitControls.js';
import { toDegrees, toRadians } from '../../lib/angles';
import type { StageOrthoView } from '../../lib/beamDirection';
import type { StageView } from '../../state/uiLayout';
import { type StageSides, toWorld } from './stageRoom';

/** For a straight view, a fixture type alone and what `F` frames. */
const MARGIN = 1.15;
/**
 * The angle is fixed from left to right, not up and down. A view of another height therefore keeps its scale,
 * and the stage has the same size in views that are equally wide.
 */
const FIELD_OF_VIEW_ACROSS_DEG = 58;
/**
 * Up to this shape (width over height) the opening pose shows the whole stage. In a wider view the camera
 * steps back.
 */
const HOME_ASPECT = 1.25;
/** The angle above the middle of a fixture type alone, so the grid through its origin looks like a floor. */
const BODY_VIEW_RISE_DEG = 20;
/** Around a fixture type alone the camera may also look up from below, but not straight up. */
const BODY_MAX_POLAR = Math.PI * 0.95;
/** Over a stage the camera never looks from below the floor. */
const STAGE_MAX_POLAR = Math.PI * 0.495;
/**
 * The share of the remaining move per frame after the pointer lets go. The default of three.js (0.05) glides
 * too long.
 */
const DAMPING = 0.25;
/** For `F` and `Home`. */
const FLIGHT_MS = 200;
const FLOOR_AIR_M = 0.05;
/** From the pivot, so zooming in towards a point slows down near it. */
const MIN_DISTANCE_M = 0.1;
const ZOOM_RANGE = { min: 0.2, max: 200 } as const;
/** Keeps a single lamp from filling the view. */
const MIN_FRAMED_RADIUS_M = 0.3;

/** The position, the pivot, and the zoom of a straight view. */
interface CameraStand {
  readonly position: THREE.Vector3;
  readonly target: THREE.Vector3;
  readonly zoom: number;
}

interface CameraGoal extends CameraStand {
  /**
   * The distance from the top edge of the view to the line of sight, in widths of the view. Half the height
   * of the view puts the pivot in the middle.
   */
  readonly sightDrop: number;
}

/** Taken over by the next big stage, because each mode builds its own scene. */
export interface StageCameraPose extends CameraGoal {
  readonly view: StageView;
  /** Not moved by hand since it opened, so the next view opens at its own home. */
  readonly atHome: boolean;
  /** On a stage of another size the pose would frame it wrong. */
  readonly size: StageSides;
}

/** In pixels. */
interface ViewSize {
  readonly width: number;
  readonly height: number;
}

/** The move of `F` or `Home`. */
interface Flight {
  readonly from: CameraGoal;
  readonly to: CameraGoal;
  readonly startedAt: number;
}

const offset = new THREE.Vector3();
const fromSpherical = new THREE.Spherical();
const toSpherical = new THREE.Spherical();

/**
 * The perspective and the straight camera with their controls. The right button turns the perspective, and
 * pans it with Shift or Ctrl, because a touchpad has no middle button. The middle button pans. In a straight
 * view both pan. The left button belongs to the stage. The zoom goes towards the pointer by a share of the
 * distance.
 *
 * The picture hangs from the top edge of the view, and its width sets the scale. A higher view shows more at
 * the bottom, and nothing else moves. The perspective shifts its lens for this (`sightDrop`), because moving
 * or tilting the camera would change the picture. A straight view moves instead. `Home` and `F` put the pivot
 * back in the middle of the view.
 */
export class StageCamera {
  view: StageView = 'perspective';
  readonly ortho = new THREE.OrthographicCamera(-1, 1, 1, -1, 0.1, 1000);
  private readonly perspective = new THREE.PerspectiveCamera(
    FIELD_OF_VIEW_ACROSS_DEG,
    1,
    0.05,
    1000,
  );
  private readonly orbit: OrbitControls;
  private readonly orthoPan: OrbitControls;
  private readonly host: HTMLElement;
  /** A fixture type alone has no floor to stay above. */
  private seesBody = false;
  private flight: Flight | null = null;
  /** Null until the host has a size. */
  private fitted: ViewSize | null = null;
  /** In the units of `CameraGoal`. */
  private sightDrop = 0.5;
  /**
   * The stage opened before its host had a size, so the pivot must be put in the middle again with the first
   * real size. A pose from another big stage does not need this: it counts in widths of the view.
   */
  private sightAwaitsView = false;
  /**
   * What each camera is at the home of, until it is moved by hand. Until then a new size of the view fits the
   * whole again.
   */
  private perspectiveHome: StageSides | null = null;
  private straightHome: { size: StageSides; centerZ: number } | null = null;

  constructor(host: HTMLElement, canvas: HTMLCanvasElement, onChange: () => void) {
    this.host = host;
    this.orbit = new OrbitControls(this.perspective, canvas);
    this.orbit.mouseButtons = { LEFT: null, MIDDLE: THREE.MOUSE.PAN, RIGHT: THREE.MOUSE.ROTATE };
    this.orbit.maxPolarAngle = STAGE_MAX_POLAR;
    this.orbit.minDistance = MIN_DISTANCE_M;
    this.orthoPan = new OrbitControls(this.ortho, canvas);
    this.orthoPan.enableRotate = false;
    this.orthoPan.enabled = false;
    this.orthoPan.mouseButtons = { LEFT: null, MIDDLE: THREE.MOUSE.PAN, RIGHT: THREE.MOUSE.PAN };
    this.orthoPan.minZoom = ZOOM_RANGE.min;
    this.orthoPan.maxZoom = ZOOM_RANGE.max;
    for (const controls of [this.orbit, this.orthoPan]) {
      controls.zoomToCursor = true;
      controls.enableDamping = true;
      controls.dampingFactor = DAMPING;
      controls.addEventListener('change', onChange);
      controls.addEventListener('start', () => {
        this.flight = null;
        this.leaveHome();
      });
    }
    this.orbit.addEventListener('change', this.keepAboveFloor);
    this.measure();
    this.sightDrop = this.middleDrop;
  }

  get current(): THREE.Camera {
    return this.view === 'perspective' ? this.perspective : this.ortho;
  }

  private get controls(): OrbitControls {
    return this.view === 'perspective' ? this.orbit : this.orthoPan;
  }

  /**
   * Must run before the controls get the press. OrbitControls swaps turning and panning while Shift or Ctrl
   * is held. Here the middle button always pans, and so does every button in a straight view, so with a
   * modifier they are set to turn.
   */
  pressed(event: PointerEvent) {
    const swapped = event.shiftKey || event.ctrlKey || event.metaKey;
    const pans = swapped ? THREE.MOUSE.ROTATE : THREE.MOUSE.PAN;
    this.orbit.mouseButtons = { LEFT: null, MIDDLE: pans, RIGHT: THREE.MOUSE.ROTATE };
    this.orthoPan.mouseButtons = { LEFT: null, MIDDLE: pans, RIGHT: pans };
  }

  /** While the pointer drags something in it. */
  holdStraight(held: boolean) {
    this.orthoPan.enabled = !held && this.view !== 'perspective';
  }

  /**
   * Continues the glide or the flight. True while the camera moves, so the scene draws the next frame too.
   */
  tick(now: number): boolean {
    const flight = this.flight;
    if (!flight) return this.controls.update();
    const share = Math.min(1, (now - flight.startedAt) / FLIGHT_MS);
    this.standAtGoal(between(flight.from, flight.to, 1 - (1 - share) ** 3, this.view));
    if (share >= 1) this.flight = null;
    return true;
  }

  /** From the audience, from the front right and above. */
  aimPerspective(size: StageSides) {
    this.flight = null;
    this.perspectiveHome = size;
    this.standAtGoal(this.inTheMiddle(this.stageHome(size)), 'perspective');
    this.sightAwaitsView = !this.fitted;
  }

  /** Around `centerZ`, from the front and a little above, or from where the camera already looks. */
  aimAtBody(size: StageSides, centerZ: number, fromFront: boolean) {
    this.seesBody = true;
    this.perspectiveHome = null;
    this.orbit.maxPolarAngle = BODY_MAX_POLAR;
    this.flight = null;
    this.standAtGoal(this.bodyHome(size, centerZ, fromFront), 'perspective');
    this.sightAwaitsView = !this.fitted;
  }

  /**
   * A straight view looks at `centerZ`: the floor of the stage from above, half its height from the front and
   * the side, or the middle of a fixture type.
   */
  setView(view: StageView, size: StageSides, centerZ: number) {
    this.view = view;
    this.flight = null;
    this.orbit.enabled = view === 'perspective';
    this.orthoPan.enabled = view !== 'perspective';
    if (view === 'perspective') return;
    // Up on the screen is upstage from above, and the ceiling from the front and the side.
    this.ortho.up.copy(view === 'top' ? toWorld(0, 1, 0) : toWorld(0, 0, 1));
    this.straightHome = null;
    this.fit(size);
    this.straightHome = { size, centerZ };
    this.standAtGoal(this.straightGoal(view, size, centerZ), view);
  }

  /** To the whole stage at the angle it opened with, or to the fixture type from the front. */
  showWhole(size: StageSides, centerZ: number) {
    const { view } = this;
    if (view !== 'perspective') {
      this.straightHome = { size, centerZ };
      this.flyTo(this.straightGoal(view, size, centerZ));
    } else if (this.seesBody) this.flyTo(this.bodyHome(size, centerZ, true));
    else {
      this.perspectiveHome = size;
      this.flyTo(this.inTheMiddle(this.stageHome(size)));
    }
  }

  /** `sphere` is in world space. The direction of view stays, and its middle becomes the pivot. */
  frame(sphere: THREE.Sphere) {
    this.leaveHome();
    const radius = Math.max(MIN_FRAMED_RADIUS_M, sphere.radius) * MARGIN;
    const controls = this.controls;
    if (this.view === 'perspective') {
      const { across, up } = halfAngles(this.aspect);
      const away = radius / Math.sin(Math.min(across, up));
      const direction = offset.copy(this.perspective.position).sub(controls.target).normalize();
      this.flyTo(
        this.inTheMiddle({
          position: sphere.center.clone().addScaledVector(direction, away),
          target: sphere.center.clone(),
          zoom: 1,
        }),
      );
      return;
    }
    const { ortho } = this;
    const reach = Math.min(ortho.top - ortho.bottom, ortho.right - ortho.left) / 2;
    const zoom = THREE.MathUtils.clamp(reach / radius, ZOOM_RANGE.min, ZOOM_RANGE.max);
    this.flyTo(
      this.inTheMiddle({
        position: sphere.center.clone().add(offset.copy(ortho.position).sub(controls.target)),
        target: sphere.center.clone(),
        zoom,
      }),
    );
  }

  pose({ width, depth, height }: StageSides): StageCameraPose {
    const atHome = this.view === 'perspective' ? this.perspectiveHome : this.straightHome;
    return {
      view: this.view,
      atHome: atHome !== null,
      size: { width, depth, height },
      ...this.goalNow(),
    };
  }

  /** Only if the pose was taken in this view and on a stage of this size. */
  standAt(pose: StageCameraPose, size: StageSides) {
    const same =
      pose.view === this.view &&
      pose.size.width === size.width &&
      pose.size.depth === size.depth &&
      pose.size.height === size.height;
    // The home of this view already fits its size.
    if (!same || pose.atHome) return;
    this.flight = null;
    this.leaveHome();
    this.standAtGoal(pose, this.view);
    this.sightAwaitsView = false;
  }

  /**
   * Fits both cameras to the host and keeps the picture at the top edge of the view. The width keeps what it
   * shows: the perspective its angle, the straight view the longest side of the body with a margin, from
   * which the zoom counts.
   */
  fit(size: StageSides) {
    // Taken before the size changes, because a straight view is measured from the top edge.
    const kept = this.fitted && this.view !== 'perspective' ? this.goalNow() : null;
    this.measure();
    const { width, height } = this.viewSize;
    const halfAcross = reachAcross(size);
    const halfUp = (halfAcross * height) / width;
    this.ortho.left = -halfAcross;
    this.ortho.right = halfAcross;
    this.ortho.top = halfUp;
    this.ortho.bottom = -halfUp;
    this.ortho.updateProjectionMatrix();
    if (kept) this.standAtGoal(kept);
    if (this.sightAwaitsView && this.fitted) {
      this.sightDrop = this.middleDrop;
      this.sightAwaitsView = false;
    }
    // At its home it fits the whole again.
    const { view, straightHome } = this;
    if (view !== 'perspective' && straightHome) {
      this.flight = null;
      this.standAtGoal(this.straightGoal(view, straightHome.size, straightHome.centerZ));
    } else if (this.view === 'perspective' && this.perspectiveHome && !this.seesBody) {
      this.flight = null;
      this.standAtGoal(this.inTheMiddle(this.stageHome(this.perspectiveHome)));
    }
    this.shiftLens();
  }

  dispose() {
    this.orbit.dispose();
    this.orthoPan.dispose();
  }

  /** Does nothing while the host has no size. */
  private measure() {
    const { clientWidth, clientHeight } = this.host;
    if (clientWidth > 0 && clientHeight > 0) {
      this.fitted = { width: clientWidth, height: clientHeight };
    }
  }

  private get viewSize(): ViewSize {
    return this.fitted ?? { width: 1, height: 1 };
  }

  /** Width over height. */
  private get aspect(): number {
    const { width, height } = this.viewSize;
    return width / height;
  }

  /** The `sightDrop` that puts the pivot in the middle of the view. */
  private get middleDrop(): number {
    return 0.5 / this.aspect;
  }

  /** With the pivot in the middle of the view. */
  private inTheMiddle(stand: CameraStand): CameraGoal {
    return { ...stand, sightDrop: this.middleDrop };
  }

  private leaveHome() {
    if (this.view === 'perspective') this.perspectiveHome = null;
    else this.straightHome = null;
  }

  private goalNow(): CameraGoal {
    const straight = this.view !== 'perspective';
    return {
      position: (straight ? this.ortho : this.perspective).position.clone(),
      target: this.controls.target.clone(),
      zoom: straight ? this.ortho.zoom : 1,
      // A straight view always looks at its middle.
      sightDrop: straight ? this.middleDrop : this.sightDrop,
    };
  }

  /**
   * Puts the line of sight `sightDrop` below the top edge. three.js only knows the vertical angle of a
   * centered lens, so the angle is computed for the height of the view and the view offset moves the picture.
   */
  private shiftLens() {
    const { width, height } = this.viewSize;
    this.perspective.fov = toDegrees(2 * halfAngles(width / height).up);
    const centerBelowSight = height / 2 - this.sightDrop * width;
    this.perspective.setViewOffset(width, height, 0, centerBelowSight, width, height);
  }

  /**
   * `perspectiveHome`, stepped back in a view wider than `HOME_ASPECT`, so a low view still shows the whole
   * stage.
   */
  private stageHome(size: StageSides): CameraStand {
    const stand = perspectiveHome(size);
    const back = Math.max(1, this.aspect / HOME_ASPECT);
    return {
      ...stand,
      position: stand.target
        .clone()
        .add(offset.copy(stand.position).sub(stand.target).multiplyScalar(back)),
    };
  }

  /** Zoomed so the body fits the view with a margin. */
  private straightGoal(view: StageOrthoView, size: StageSides, centerZ: number): CameraGoal {
    const reach = 2 * Math.max(size.width, size.depth, size.height) + 10;
    const target = toWorld(0, 0, centerZ);
    const position = {
      top: toWorld(0, 0, centerZ + reach),
      front: toWorld(0, -reach, centerZ),
      side: toWorld(reach, 0, centerZ),
    }[view];
    const spans = {
      top: { u: size.width, v: size.depth },
      front: { u: size.width, v: size.height },
      side: { u: size.depth, v: size.height },
    }[view];
    const { ortho } = this;
    const zoom = Math.min(
      (ortho.right - ortho.left) / Math.max(spans.u, 1e-6),
      (ortho.top - ortho.bottom) / Math.max(spans.v, 1e-6),
    );
    return this.inTheMiddle({ position, target, zoom: zoom / MARGIN });
  }

  /** From the front and a little above, or from where the camera already looks. */
  private bodyHome(
    { width, depth, height }: StageSides,
    centerZ: number,
    fromFront: boolean,
  ): CameraGoal {
    const { aspect } = this;
    const rise = toRadians(BODY_VIEW_RISE_DEG);
    const seenHeight = height * Math.cos(rise) + depth * Math.sin(rise);
    const half = Math.max(seenHeight, width / aspect) / 2;
    const away = (half * MARGIN) / Math.tan(halfAngles(aspect).up) + depth / 2;
    const from = fromFront
      ? toWorld(0, -Math.cos(rise), Math.sin(rise))
      : this.perspective.position.clone().sub(this.orbit.target).normalize();
    const target = toWorld(0, 0, centerZ);
    return this.inTheMiddle({
      position: target.clone().addScaledVector(from, away),
      target,
      zoom: 1,
    });
  }

  /** Stops a glide that is still running. */
  private flyTo(to: CameraGoal) {
    const controls = this.controls;
    controls.enableDamping = false;
    controls.update();
    controls.enableDamping = true;
    this.flight = { from: this.goalNow(), to, startedAt: performance.now() };
    controls.dispatchEvent({ type: 'change' });
  }

  private standAtGoal(goal: CameraGoal, view: StageView = this.view) {
    const straight = view !== 'perspective';
    const camera = straight ? this.ortho : this.perspective;
    const controls = straight ? this.orthoPan : this.orbit;
    camera.position.copy(goal.position);
    controls.target.copy(goal.target);
    if (straight) {
      const { ortho } = this;
      ortho.zoom = goal.zoom;
      ortho.updateProjectionMatrix();
      // A straight view has no lens to shift. It moves down by the distance between its middle and the line
      // of sight of the goal, which gives the same picture.
      const lower = ((this.middleDrop - goal.sightDrop) * (ortho.right - ortho.left)) / goal.zoom;
      camera.position.addScaledVector(ortho.up, -lower);
      controls.target.addScaledVector(ortho.up, -lower);
      ortho.lookAt(controls.target);
    } else {
      this.sightDrop = goal.sightDrop;
      this.shiftLens();
    }
    controls.update();
  }

  /**
   * The pivot must stay above the floor as well. If a pan or a zoom puts it below, it slides up along the
   * line of sight to the floor.
   */
  private readonly keepAboveFloor = () => {
    if (this.seesBody) return;
    const { position } = this.perspective;
    const { target } = this.orbit;
    if (position.y < FLOOR_AIR_M) {
      const lift = FLOOR_AIR_M - position.y;
      position.y += lift;
      target.y += lift;
    }
    if (target.y < 0) target.lerpVectors(position, target, position.y / (position.y - target.y));
  };
}

/** From the audience, from the front right and above. */
function perspectiveHome({ width, depth, height }: StageSides): CameraStand {
  const scale = Math.max(width, depth) / 12;
  return {
    position: toWorld(9 * scale, -15 * scale, 8.5 * scale),
    target: toWorld(0, 0, height * 0.23),
    zoom: 1,
  };
}

/** For a centered lens. The angle across is fixed, the angle up depends on the shape of the view. */
function halfAngles(aspect: number): { across: number; up: number } {
  const across = toRadians(FIELD_OF_VIEW_ACROSS_DEG / 2);
  return { across, up: Math.atan(Math.tan(across) / aspect) };
}

/** In meters at zoom 1. The longest side counts, so top, front and side have the same scale. */
function reachAcross({ width, depth, height }: StageSides): number {
  return (Math.max(width, depth, height, 1e-6) / 2) * MARGIN;
}

/**
 * The perspective moves around the pivot, so a flight to the other side goes around the stage and not through
 * it.
 */
function between(from: CameraGoal, to: CameraGoal, share: number, view: StageView): CameraGoal {
  const target = from.target.clone().lerp(to.target, share);
  const zoom = THREE.MathUtils.lerp(from.zoom, to.zoom, share);
  const sightDrop = THREE.MathUtils.lerp(from.sightDrop, to.sightDrop, share);
  if (view !== 'perspective') {
    return { position: from.position.clone().lerp(to.position, share), target, zoom, sightDrop };
  }
  fromSpherical.setFromVector3(offset.copy(from.position).sub(from.target));
  toSpherical.setFromVector3(offset.copy(to.position).sub(to.target));
  const turn = Math.atan2(
    Math.sin(toSpherical.theta - fromSpherical.theta),
    Math.cos(toSpherical.theta - fromSpherical.theta),
  );
  fromSpherical.set(
    THREE.MathUtils.lerp(fromSpherical.radius, toSpherical.radius, share),
    THREE.MathUtils.lerp(fromSpherical.phi, toSpherical.phi, share),
    fromSpherical.theta + turn * share,
  );
  return {
    position: target.clone().add(offset.setFromSpherical(fromSpherical)),
    target,
    zoom,
    sightDrop,
  };
}
