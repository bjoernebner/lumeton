import * as THREE from 'three';

/** Up to this amount the screen shows light unchanged. Above it, light is compressed to stay below full. */
const SHOWN_AS_IT_IS = 0.6;
/** Light is soft, so on a big stage it is drawn with at most this many pixels and stretched. */
const MOST_PIXELS = 600_000;

/**
 * The light of a stage in a picture of its own, which can hold more light than a screen can show. It is laid
 * over the stage once. Each pixel is dimmed as a whole by its brightest channel, so added light gets brighter
 * up to full and keeps its hue.
 *
 * The light is not drawn together with the stage: many overlapping beams in a picture of this depth and with
 * smoothed edges are too slow for a weak graphics chip.
 */
export class StageLightPicture {
  /** In stage coordinates. Holds the light and, with the material `hides`, what stands in front of it. */
  readonly stage = new THREE.Group();
  /** Belongs to one stage. A material shared by all would keep every closed stage in memory. */
  readonly hides = new THREE.MeshBasicMaterial({ colorWrite: false });
  private readonly renderer: THREE.WebGLRenderer;
  private readonly light = new THREE.Scene();
  private readonly picture = new THREE.WebGLRenderTarget(1, 1, { type: THREE.HalfFloatType });
  private readonly material = new THREE.ShaderMaterial({
    uniforms: { picture: { value: this.picture.texture } },
    depthTest: false,
    depthWrite: false,
    transparent: true,
    blending: THREE.CustomBlending,
    blendSrc: THREE.OneFactor,
    blendDst: THREE.OneMinusSrcColorFactor,
    vertexShader: `varying vec2 vAt;
void main(){ vAt = uv; gl_Position = vec4(position.xy, 0.0, 1.0); }`,
    fragmentShader: `uniform sampler2D picture; varying vec2 vAt;
const float KNEE = ${SHOWN_AS_IT_IS.toFixed(2)};
void main(){
vec3 light = texture2D(picture, vAt).rgb;
float most = max(light.r, max(light.g, light.b));
if (most <= 0.0) discard;
float over = max(0.0, most - KNEE) / (1.0 - KNEE);
float shown = min(most, KNEE) + (1.0 - KNEE) * (1.0 - exp(-over));
gl_FragColor = sRGBTransferOETF(vec4(light * shown / most, 1.0)); }`,
  });
  private readonly sheet = new THREE.Mesh(new THREE.PlaneGeometry(2, 2), this.material);
  private readonly size = new THREE.Vector2();

  /** `turned` is the rotation of the stage in the world. */
  constructor(renderer: THREE.WebGLRenderer, turned: THREE.Quaternion) {
    this.renderer = renderer;
    this.sheet.frustumCulled = false;
    this.stage.quaternion.copy(turned);
    this.light.add(this.stage);
  }

  render(camera: THREE.Camera) {
    const { renderer, size } = this;
    renderer.getDrawingBufferSize(size);
    const share = Math.min(1, Math.sqrt(MOST_PIXELS / (size.x * size.y)));
    this.picture.setSize(Math.ceil(size.x * share), Math.ceil(size.y * share));
    renderer.setRenderTarget(this.picture);
    renderer.setClearColor(0x000000);
    renderer.render(this.light, camera);
    renderer.setRenderTarget(null);
    renderer.autoClear = false;
    renderer.render(this.sheet, camera);
    renderer.autoClear = true;
  }

  dispose() {
    this.picture.dispose();
    this.hides.dispose();
    this.material.dispose();
    this.sheet.geometry.dispose();
  }
}
