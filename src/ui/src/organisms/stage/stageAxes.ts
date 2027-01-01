import * as THREE from 'three';
import { KEY_COMMANDS } from '../../lib/keyCommands';
import type { StageView } from '../../state/uiLayout';

const SVG = 'http://www.w3.org/2000/svg';
const SIZE_PX = 76;
const ARM_PX = 20;
const LETTER_PX = 28;
/** The clickable disc around a letter and the square in the middle. */
const DISC_R_PX = 8;
const MIDDLE_PX = 10;
/** An axis shorter than this share of its arm points into the view and is hidden. */
const MIN_ACROSS = 0.35;

const NAMES = ['x', 'y', 'z'] as const;
/** For x, y and z. */
const VIEW_ALONG: readonly StageView[] = ['side', 'front', 'top'];
/** As the audience sees it. */
const STAGE_DIRECTIONS = ['left to right', 'front to back', 'bottom to top'] as const;
/** Below this an axis still counts as lying across the view, not as pointing away. */
const LEVEL = 1e-3;

interface Arm {
  readonly line: SVGLineElement;
  readonly letter: SVGGraphicsElement;
}

export const showsAcross = (across: number) => across >= MIN_ACROSS;

const viewFromAxes = new THREE.Matrix4();
const direction = new THREE.Vector3();

function svgElement<K extends keyof SVGElementTagNameMap>(name: K): SVGElementTagNameMap[K] {
  return document.createElementNS(SVG, name);
}

/**
 * The axis cross in the corner of the stage. A click on an axis looks along it, a click on the middle shows
 * the perspective, and a double-click on the middle shows the whole stage. The tooltips say where an axis
 * points only on a stage, because a fixture type alone has no front.
 */
export class StageAxes {
  private readonly svg = svgElement('svg');
  private readonly arms: readonly Arm[];
  private readonly middle: SVGRectElement;
  /** The last drawn matrix, so a still camera touches no element. */
  private readonly drawn = new THREE.Matrix4();

  constructor(
    host: HTMLElement,
    axesOf: 'stage' | 'fixtureType',
    onPick: (view: StageView) => void,
    onWhole: () => void,
  ) {
    this.svg.setAttribute('class', 'stage3d-axes');
    this.svg.setAttribute('viewBox', `${-SIZE_PX / 2} ${-SIZE_PX / 2} ${SIZE_PX} ${SIZE_PX}`);
    this.arms = NAMES.map((name, axis) => {
      const line = svgElement('line');
      line.setAttribute('class', `is-${name}`);
      const text = svgElement('text');
      text.textContent = name;
      const view = VIEW_ALONG[axis];
      if (!view) return { line, letter: text };
      const disc = svgElement('g');
      disc.setAttribute('class', 'stage3d-axes-disc');
      const circle = svgElement('circle');
      circle.setAttribute('r', String(DISC_R_PX));
      const title =
        axesOf === 'stage' ? `${name}: ${STAGE_DIRECTIONS[axis]} · ${view} view` : `${view} view`;
      disc.append(titled(title), circle, text);
      disc.addEventListener('click', () => onPick(view));
      return { line, letter: disc };
    });
    // The lines lie under the middle and the letters.
    this.svg.append(...this.arms.map((arm) => arm.line));
    const middle = svgElement('rect');
    middle.setAttribute('class', 'stage3d-axes-middle');
    middle.setAttribute('x', String(-MIDDLE_PX / 2));
    middle.setAttribute('y', String(-MIDDLE_PX / 2));
    middle.setAttribute('width', String(MIDDLE_PX));
    middle.setAttribute('height', String(MIDDLE_PX));
    middle.append(titled(`3D; double-click: whole stage (${KEY_COMMANDS.showWholeStage.cap})`));
    middle.addEventListener('click', () => onPick('perspective'));
    middle.addEventListener('dblclick', onWhole);
    this.svg.append(middle);
    this.middle = middle;
    this.svg.append(...this.arms.map((arm) => arm.letter));
    host.append(this.svg);
    this.drawn.makeScale(0, 0, 0);
  }

  /** The middle is lit in the perspective. */
  showView(view: StageView) {
    this.middle.classList.toggle('is-on', view === 'perspective');
  }

  /** `worldFromAxes` turns the axes into world space. */
  draw(camera: THREE.Camera, worldFromAxes: THREE.Matrix4) {
    viewFromAxes.multiplyMatrices(camera.matrixWorldInverse, worldFromAxes).setPosition(0, 0, 0);
    if (viewFromAxes.equals(this.drawn)) return;
    this.drawn.copy(viewFromAxes);
    this.arms.forEach(({ line, letter }, axis) => {
      direction.setFromMatrixColumn(viewFromAxes, axis);
      const across = Math.hypot(direction.x, direction.y);
      const shown = showsAcross(across) ? '' : 'none';
      line.style.display = letter.style.display = shown;
      // The camera looks along its own -z.
      const away = direction.z < -LEVEL;
      line.classList.toggle('is-away', away);
      letter.classList.toggle('is-away', away);
      line.setAttribute('x2', String(direction.x * ARM_PX));
      line.setAttribute('y2', String(-direction.y * ARM_PX));
      // The letter keeps its distance from the center, however short the arm is.
      const reach = (ARM_PX * across + LETTER_PX - ARM_PX) / Math.max(across, MIN_ACROSS);
      letter.setAttribute('transform', `translate(${direction.x * reach} ${-direction.y * reach})`);
    });
  }

  dispose() {
    this.svg.remove();
  }
}

/** An SVG element shows its tooltip from a `title` child. */
function titled(text: string): SVGTitleElement {
  const title = svgElement('title');
  title.textContent = text;
  return title;
}
