import * as THREE from 'three';
import { toRadians } from '../../lib/angles';
import type { GoboImage, LightPreview } from '../../protocol/wireTypes';
import { beamShare, type LensSize } from '../../lib/fixtureLens';
import {
  CONE_END_SHARE,
  CONE_FADE_OUT,
  CONE_STRENGTH,
  DARK_LEVEL,
  FROST_FADE,
  GLOW_DIAMETERS,
  GLOW_MIN_PX,
  GLOW_RING_SHARE,
  GLOW_STRENGTH,
  HOT_CORE,
  IRIS_CLOSED_WIDTH,
  OPEN_BEAM_M,
  PRISM_WIDTH,
  SPOT_STRENGTH,
  ZOOM_HALF_ANGLE_DEG,
} from './beamLook';
import { GoboPictures } from './goboPictures';

/** Limits how far the spot of a flat beam stretches over the floor. A longer one only hides the others. */
const MAX_SPOT_STRETCH = 2;
/** The share of light that the wall of a cone shows edge on, compared to face on. */
const CONE_EDGE_SHARE = 0.12;
/** Below this the wall fades out; 0 is edge on and 1 is face on. */
const CONE_SOFT_EDGE = 0.35;
/** The share of a glow seen from behind its lens. */
const GLOW_BEHIND_SHARE = 0.2;

/** Three.js itself keeps only the matrix of each instance. */
const instanced = `attribute vec3 beamColor; attribute float beamStrength;
varying vec3 vColor; varying float vStrength;`;

/** `depth` runs from 0 to 1 in the middle of the core. */
const hotCore = `vec3 hotCore(vec3 hue, float level, float depth) {
  return mix(hue, vec3(1.0), ${HOT_CORE.toFixed(2)} * smoothstep(0.5, 1.0, level) * depth); }`;

/**
 * Beams add up like light: crossing colors mix, and a second beam of the same color makes it stronger. The
 * shaders write amounts of light, not screen colors. `StageLightPicture` brings the sum to the screen.
 */
const ADDS_LIGHT = {
  transparent: true,
  depthWrite: false,
  blending: THREE.CustomBlending,
  blendEquation: THREE.AddEquation,
  blendSrc: THREE.OneFactor,
  blendDst: THREE.OneFactor,
} as const;

/**
 * The cone as haze, strongest at the lens and where a wall is seen face on, so its edges are soft.
 * `beamStart` is the width at the lens as a share of the width at the end. The view meets two walls, so each
 * adds half the light.
 */
function coneMaterial(): THREE.ShaderMaterial {
  return new THREE.ShaderMaterial({
    ...ADDS_LIGHT,
    side: THREE.DoubleSide,
    // uv.y is 1 at the lens. The cone is scaled unevenly, so its normal needs the inverse of that scale.
    vertexShader: `${instanced} attribute float beamStart; varying float vT; varying vec3 vNormal; varying vec3 vToEye;
void main(){ vT = uv.y; vColor = beamColor; vStrength = beamStrength;
mat3 stageFromCone = mat3(instanceMatrix);
vec3 scaleSquared = vec3(dot(stageFromCone[0], stageFromCone[0]),
  dot(stageFromCone[1], stageFromCone[1]), dot(stageFromCone[2], stageFromCone[2]));
vNormal = mat3(modelViewMatrix)
  * (stageFromCone * (vec3(position.xy, 1.0 - beamStart) / scaleSquared));
vec3 onCone = vec3(position.xy * mix(1.0, beamStart, vT), position.z);
vec4 at = modelViewMatrix * instanceMatrix * vec4(onCone, 1.0);
// A straight view looks along one direction everywhere.
vToEye = projectionMatrix[3][3] > 0.5 ? vec3(0.0, 0.0, 1.0) : -at.xyz;
gl_Position = projectionMatrix * at; }`,
    fragmentShader: `varying vec3 vColor; varying float vStrength; varying float vT;
${hotCore}
varying vec3 vNormal; varying vec3 vToEye;
void main(){
// At an edge a pixel may read a little past the end of the cone.
float along = clamp(vT, 0.0, 1.0);
float faceOn = min(1.0, abs(dot(normalize(vNormal), normalize(vToEye))));
float haze = mix(${CONE_EDGE_SHARE.toFixed(2)}, 1.0, pow(faceOn, 0.8))
  * mix(${CONE_END_SHARE.toFixed(2)}, 1.0, along) * smoothstep(0.0, ${CONE_FADE_OUT.toFixed(2)}, along);
// The light picture smooths no edges, so the cone has none.
haze *= smoothstep(0.0, ${CONE_SOFT_EDGE.toFixed(2)}, faceOn);
float core = pow(along, 5.0) * pow(faceOn, 3.0);
vec3 light = hotCore(vColor, vStrength / ${CONE_STRENGTH.toFixed(2)}, core) * vStrength * haze;
gl_FragColor = 0.5 * sRGBTransferEOTF(vec4(light, 1.0)); }`,
  });
}

/**
 * The lens filled with light and a glow around it that grows with the light. It always faces the view, so the
 * color can be seen from far away. Its instance is turned like the lens, so the glow is weaker from behind.
 */
function glowMaterial(viewSize: { value: THREE.Vector2 }): THREE.ShaderMaterial {
  return new THREE.ShaderMaterial({
    ...ADDS_LIGHT,
    uniforms: { viewSize },
    vertexShader: `${instanced} uniform vec2 viewSize; varying vec2 vDisc; varying float vLens;
void main(){ vDisc = position.xy; vColor = beamColor;
float diameter = length(instanceMatrix[0].xyz);
vec4 middle = modelViewMatrix * instanceMatrix * vec4(0.0, 0.0, 0.0, 1.0);
vec3 toEye = projectionMatrix[3][3] > 0.5 ? vec3(0.0, 0.0, 1.0) : normalize(-middle.xyz);
vec3 beam = normalize(mat3(modelViewMatrix) * -instanceMatrix[2].xyz);
vStrength = beamStrength
  * mix(${GLOW_BEHIND_SHARE.toFixed(2)}, 1.0, smoothstep(-0.6, 0.0, dot(beam, toEye)));
// In front of the face of the lens, which would cut through it.
middle.xyz += toEye * 0.6 * diameter;
vec4 at = projectionMatrix * middle;
float diameters = mix(${GLOW_DIAMETERS.faint.toFixed(2)}, ${GLOW_DIAMETERS.full.toFixed(2)}, beamStrength);
float reach = max(projectionMatrix[1][1] * diameter * diameters,
  ${GLOW_MIN_PX.toFixed(1)} * 2.0 / viewSize.y * at.w);
// The radius of the lens as a share of the glow.
vLens = projectionMatrix[1][1] * diameter * 0.5 / reach;
at.xy += position.xy * reach * vec2(viewSize.y / viewSize.x, 1.0);
gl_Position = at; }`,
    fragmentShader: `varying vec3 vColor; varying float vStrength; varying vec2 vDisc; varying float vLens;
${hotCore}
void main(){
float r = length(vDisc);
float ring = max(0.0, 1.0 - r) / (1.0 - vLens);
float edge = fwidth(r);
float shine = mix(1.0, ${GLOW_RING_SHARE.toFixed(2)} * ring * ring, smoothstep(vLens - edge, vLens + edge, r));
float core = 1.0 - smoothstep(0.0, 1.3 * vLens, r);
gl_FragColor = sRGBTransferEOTF(
  vec4(hotCore(vColor, vStrength, core) * vStrength * shine, 1.0)); }`,
  });
}

/**
 * `spotShape` holds the gobo (0 for open), the prism, the frost and the turn of the plane on the floor. The
 * shader takes this turn back, so a gobo keeps its direction while the beam moves. `spotPicture` is the layer
 * in `goboPictures`.
 */
const spotFragment = `varying vec3 vColor; varying float vStrength; varying vec2 vDisc;
varying vec4 vShape; varying float vPicture;
uniform highp sampler2DArray goboPictures;

const float TAU = 6.2831853;

void main() {
  float pixel = length(fwidth(vDisc));
  vec2 p = vec2(
    vDisc.x * cos(vShape.w) - vDisc.y * sin(vShape.w),
    vDisc.x * sin(vShape.w) + vDisc.y * cos(vShape.w));
  if (vShape.y > 0.5) {
    // Three discs side by side fill the round of the beam.
    float angle = mod(round((atan(p.y, p.x) - 0.25 * TAU) / (TAU / 3.0)), 3.0) * TAU / 3.0;
    p = (p - 0.536 * vec2(-sin(angle), cos(angle))) / 0.464;
    pixel /= 0.464;
  }
  float r = length(p);
  float frost = vShape.z;
  // The whole colour in the middle, nothing at the rim.
  float fade = r < 0.55 ? mix(1.0, 0.55, r / 0.55) : 0.55 * max(0.0, 1.0 - r) / 0.45;
  // Frost takes the bright middle away and leaves a pale, even haze.
  float haze = 0.5 * max(0.0, 1.0 - r * r);
  if (vShape.x > 0.5) {
    float blur = max(pixel, 0.5 * frost);
    // A gobo is in focus: an even disc with a clear rim.
    fade = 1.0 - smoothstep(1.0 - max(2.0 * pixel, 0.06), 1.0, r);
    // A picture is already split into light and dark; its edge blurs with the frost.
    float pattern = smoothstep(0.5 - blur, 0.5 + blur,
      texture(goboPictures, vec3(0.5 + 0.5 * p.x, 0.5 - 0.5 * p.y, vPicture)).r);
    fade *= pattern;
    haze *= pattern;
  }
  fade = mix(fade, haze, frost);
  gl_FragColor = sRGBTransferEOTF(vec4(vColor * fade * vStrength, 1.0));
}`;

function spotMaterial(pictures: GoboPictures): THREE.ShaderMaterial {
  return new THREE.ShaderMaterial({
    ...ADDS_LIGHT,
    uniforms: { goboPictures: pictures.uniform },
    vertexShader: `${instanced} attribute vec4 spotShape; attribute float spotPicture;
varying vec4 vShape; varying vec2 vDisc; varying float vPicture;
void main(){ vDisc = uv * 2.0 - 1.0; vShape = spotShape; vPicture = spotPicture;
vColor = beamColor; vStrength = beamStrength;
gl_Position = projectionMatrix * modelViewMatrix * instanceMatrix * vec4(position, 1.0); }`,
    fragmentShader: spotFragment,
  });
}

/** From the lens along -Z. The shader narrows it to the width of the lens. */
const unitCone = () =>
  new THREE.CylinderGeometry(1, 1, 1, 32, 1, true).translate(0, -0.5, 0).rotateX(Math.PI / 2);

class BeamInstances {
  readonly mesh: THREE.InstancedMesh<THREE.BufferGeometry, THREE.ShaderMaterial>;
  private readonly color: THREE.InstancedBufferAttribute;
  private readonly strength: THREE.InstancedBufferAttribute;
  count = 0;

  constructor(geometry: THREE.BufferGeometry, material: THREE.ShaderMaterial, capacity: number) {
    this.color = new THREE.InstancedBufferAttribute(new Float32Array(capacity * 3), 3);
    this.strength = new THREE.InstancedBufferAttribute(new Float32Array(capacity), 1);
    geometry.setAttribute('beamColor', this.color);
    geometry.setAttribute('beamStrength', this.strength);
    this.mesh = new THREE.InstancedMesh(geometry, material, capacity);
    // The instances move every frame, so a bounding sphere would always be out of date.
    this.mesh.frustumCulled = false;
    this.mesh.count = 0;
  }

  push(matrix: THREE.Matrix4, color: THREE.Color, strength: number) {
    const index = this.count++;
    this.mesh.setMatrixAt(index, matrix);
    this.color.setXYZ(index, color.r, color.g, color.b);
    this.strength.setX(index, strength);
  }

  publish() {
    this.mesh.count = this.count;
    this.mesh.visible = this.count > 0;
    this.mesh.instanceMatrix.needsUpdate = true;
    this.color.needsUpdate = true;
    this.strength.needsUpdate = true;
  }

  dispose() {
    this.mesh.removeFromParent();
    this.mesh.geometry.dispose();
    this.mesh.dispose();
  }
}

class ConeInstances extends BeamInstances {
  private readonly start: THREE.InstancedBufferAttribute;

  constructor(material: THREE.ShaderMaterial, capacity: number) {
    const cone = unitCone();
    super(cone, material, capacity);
    this.start = new THREE.InstancedBufferAttribute(new Float32Array(capacity), 1);
    cone.setAttribute('beamStart', this.start);
  }

  /** For the next cone: the width at the lens as a share of the width at the end. */
  startNext(share: number) {
    this.start.setX(this.count, share);
  }

  override publish() {
    super.publish();
    this.start.needsUpdate = true;
  }
}

class SpotInstances extends BeamInstances {
  private readonly shape: THREE.InstancedBufferAttribute;
  private readonly picture: THREE.InstancedBufferAttribute;

  constructor(material: THREE.ShaderMaterial, capacity: number) {
    const plane = new THREE.PlaneGeometry(1, 1);
    super(plane, material, capacity);
    this.shape = new THREE.InstancedBufferAttribute(new Float32Array(capacity * 4), 4);
    this.picture = new THREE.InstancedBufferAttribute(new Float32Array(capacity), 1);
    plane.setAttribute('spotShape', this.shape);
    plane.setAttribute('spotPicture', this.picture);
  }

  /**
   * For the next spot. `turn` is the turn of its plane on the floor, and `pictureLayer` is -1 without a gobo
   * picture.
   */
  shapeNext(light: LightPreview, turn: number, pictureLayer: number) {
    const place = light.gobo?.place ?? 0;
    this.shape.setXYZW(this.count, place, light.prism ? 1 : 0, light.frost ?? 0, turn);
    this.picture.setX(this.count, pictureLayer);
  }

  override publish() {
    super.publish();
    this.shape.needsUpdate = true;
    this.picture.needsUpdate = true;
  }
}

/** The radius of the beam one meter from the lens. */
function beamSpread(light: LightPreview, halfAngleDeg: number): number {
  const { narrow, wide } = ZOOM_HALF_ANGLE_DEG;
  const angle =
    light.zoom === undefined ? halfAngleDeg : THREE.MathUtils.lerp(narrow, wide, light.zoom);
  const iris = THREE.MathUtils.lerp(IRIS_CLOSED_WIDTH, 1, light.iris ?? 1);
  return Math.tan(toRadians(angle)) * iris * (light.prism ? PRISM_WIDTH : 1);
}

const lensToCone = new THREE.Matrix4();
const lensToGlow = new THREE.Matrix4();
const placed = new THREE.Matrix4();
const face = new THREE.Vector3();
const dir = new THREE.Vector3();
const hue = new THREE.Color();
const spotTurn = new THREE.Quaternion();
const spotSize = new THREE.Vector3();
const Z_AXIS = new THREE.Vector3(0, 0, 1);

/**
 * The light of all lenses: one instanced mesh each for cones, spots and glows, so a matrix costs three draw
 * calls like a single PAR.
 */
export class StageBeams {
  private readonly stage: THREE.Object3D;
  private readonly coneMaterial = coneMaterial();
  private readonly pictures: GoboPictures;
  private readonly spotMaterial: THREE.ShaderMaterial;
  private readonly viewSize = { value: new THREE.Vector2(1000, 1000) };
  private readonly glowMaterial = glowMaterial(this.viewSize);
  private cones: ConeInstances | null = null;
  private spots: SpotInstances | null = null;
  private glows: BeamInstances | null = null;
  private capacity = 0;

  /** `onPictureRead` must draw the beams again: a gobo picture has replaced its number. */
  constructor(stage: THREE.Object3D, onPictureRead: () => void) {
    this.stage = stage;
    this.pictures = new GoboPictures(onPictureRead);
    this.spotMaterial = spotMaterial(this.pictures);
  }

  /** In pixels, for the smallest glow. */
  setViewSize(width: number, height: number) {
    this.viewSize.value.set(width, height);
  }

  /** Only grows, so moving a fixture does not allocate. */
  reserve(lenses: number) {
    if (this.cones && lenses <= this.capacity) return;
    this.capacity = Math.max(lenses, 2 * this.capacity, 1);
    this.cones?.dispose();
    this.spots?.dispose();
    this.glows?.dispose();
    this.cones = new ConeInstances(this.coneMaterial, this.capacity);
    this.spots = new SpotInstances(this.spotMaterial, this.capacity);
    this.glows = new BeamInstances(new THREE.PlaneGeometry(2, 2), this.glowMaterial, this.capacity);
    this.stage.add(this.cones.mesh, this.spots.mesh, this.glows.mesh);
  }

  get lit(): boolean {
    return (this.glows?.count ?? 0) > 0;
  }

  /** Starts a frame without light. */
  begin() {
    if (this.cones) this.cones.count = 0;
    if (this.spots) this.spots.count = 0;
    if (this.glows) this.glows.count = 0;
  }

  /**
   * `stageFromLens` is rigid and looks along -Z. `halfAngleDeg` counts for a fixture without a zoom. A cone
   * that reaches the floor also leaves a spot there.
   */
  add(
    stageFromLens: THREE.Matrix4,
    lens: LensSize,
    halfAngleDeg: number,
    light: LightPreview | undefined,
    goboImage: GoboImage | undefined | null,
  ) {
    const { cones, spots, glows } = this;
    if (!cones || !spots || !glows || !light || cones.count >= this.capacity) return;
    const { r, g, b } = light.color;
    const level = Math.max(r, g, b);
    if (level <= DARK_LEVEL) return;
    const faceZ = -lens.length / 2;
    const share = beamShare(lens);
    // The hue has full brightness; the level sets how much light it adds.
    hue.setRGB(r / level, g / level, b / level);
    lensToGlow.makeScale(lens.diameter, lens.diameter, lens.diameter).setPosition(0, 0, faceZ);
    placed.multiplyMatrices(stageFromLens, lensToGlow);
    glows.push(placed, hue, level * GLOW_STRENGTH);

    face.set(0, 0, faceZ).applyMatrix4(stageFromLens);
    dir.set(0, 0, -1).transformDirection(stageFromLens);
    const hitsFloor = dir.z < -DARK_LEVEL && face.z > 0;
    const reach = hitsFloor ? face.z / -dir.z : OPEN_BEAM_M;
    const length = reach * share;
    const radius = beamSpread(light, halfAngleDeg) * length;
    lensToCone.makeScale(radius, radius, length).setPosition(0, 0, faceZ);
    placed.multiplyMatrices(stageFromLens, lensToCone);
    cones.startNext(Math.min(1, lens.diameter / 2 / radius));
    cones.push(placed, hue, level * CONE_STRENGTH * (1 - FROST_FADE * (light.frost ?? 0)));

    if (!hitsFloor || share < 1) return;
    // The cone meets the floor in an ellipse that is longer the flatter the beam falls.
    const stretch = Math.min(MAX_SPOT_STRETCH, 1 / -dir.z);
    const turn = Math.atan2(dir.y, dir.x);
    spotTurn.setFromAxisAngle(Z_AXIS, turn);
    spotSize.set(radius * 2 * stretch, radius * 2, 1);
    face.set(face.x + dir.x * length, face.y + dir.y * length, 0.01);
    placed.compose(face, spotTurn, spotSize);
    const picture = goboImage ? this.pictures.layerOf(goboImage) : -1;
    const layer =
      picture >= 0 || !light.gobo ? picture : this.pictures.layerOfNumber(light.gobo.place);
    spots.shapeNext(light, turn, layer);
    spots.push(placed, hue, level * SPOT_STRENGTH);
  }

  /** Draws the light added since `begin`. */
  end() {
    this.cones?.publish();
    this.spots?.publish();
    this.glows?.publish();
  }

  dispose() {
    this.cones?.dispose();
    this.spots?.dispose();
    this.glows?.dispose();
    this.coneMaterial.dispose();
    this.spotMaterial.dispose();
    this.glowMaterial.dispose();
    this.pictures.dispose();
  }
}
