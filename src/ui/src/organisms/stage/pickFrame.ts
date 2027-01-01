import { passedDragThreshold } from '../../lib/dragThreshold';
import type { ScreenBox, ScreenPoint } from './stageProjection';

/** The selection frame that the left button draws on free stage. */
export class PickFrame {
  private readonly element = document.createElement('div');
  private drawn: {
    readonly from: ScreenPoint;
    readonly toggles: boolean;
    box: ScreenBox | null;
  } | null = null;

  constructor(host: HTMLElement) {
    this.element.className = 'stage3d-frame';
    this.element.hidden = true;
    host.append(this.element);
  }

  get isHeld(): boolean {
    return this.drawn !== null;
  }

  /** `toggles` when Ctrl was held at the press. */
  begin(from: ScreenPoint, toggles: boolean) {
    this.drawn = { from, toggles, box: null };
  }

  moveTo({ x, y }: ScreenPoint) {
    const { drawn } = this;
    if (!drawn) return;
    const { from } = drawn;
    if (!drawn.box && !passedDragThreshold(x - from.x, y - from.y)) return;
    const left = Math.min(x, from.x);
    const top = Math.min(y, from.y);
    const right = Math.max(x, from.x);
    const bottom = Math.max(y, from.y);
    drawn.box = { left, top, right, bottom };
    const { element } = this;
    element.hidden = false;
    element.style.transform = `translate(${left}px, ${top}px)`;
    element.style.width = `${right - left}px`;
    element.style.height = `${bottom - top}px`;
  }

  /** The box is null for a click. */
  end(): { readonly box: ScreenBox | null; readonly toggles: boolean } | null {
    const { drawn } = this;
    this.drawn = null;
    this.element.hidden = true;
    return drawn;
  }

  dispose() {
    this.element.remove();
  }
}
