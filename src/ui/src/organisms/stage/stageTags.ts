import { placeOnPixel, startInView } from './overlayPlace';
import type { ScreenBox, ScreenPoint } from './stageProjection';

/** The name over a fixture. `at` is its point on the canvas. */
export interface FixtureName {
  readonly id: string;
  readonly label: string;
  /** Shown instead while a quiet label has no room. */
  readonly number: number | null;
  readonly at: ScreenPoint;
  /** Shown only because all names are on. */
  readonly quiet: boolean;
}

export interface PartName {
  readonly id: string;
  readonly name: string;
  /** Its number among the parts with the same name. */
  readonly sameNameIndex: number | null;
  /** On the canvas; 0 without a lens. */
  readonly lensPx: number;
  /** The middle of its lens on the canvas. Null behind the camera. */
  readonly at: ScreenPoint | null;
  /** The place above the gizmo, while one stands on the part. */
  readonly overGizmo: ScreenPoint | null;
  /** Shown in full even without room, because the part is hovered or selected. */
  readonly whole: boolean;
}

const overlap = (a: ScreenBox, b: ScreenBox) =>
  a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom;

/** Between a fixture and its name. */
const TAG_AIR_PX = 10;
/** The rough width of one character, to leave out names that do not fit a lens. */
const CHARACTER_PX = 6.6;
/** Between the keys in the corner and a name below them. */
const UNDER_KEYS_PX = 2;

/** HTML elements that the scene moves by transform. */
export class StageTags {
  private readonly host: HTMLElement;
  private readonly keys: HTMLElement | null;
  private tags = new Map<string, HTMLElement>();
  /** Measuring makes the browser lay out, so each text is measured once. */
  private readonly sizes = new Map<string, { width: number; height: number }>();

  constructor(host: HTMLElement, keys: HTMLElement | null) {
    this.host = host;
    this.keys = keys;
  }

  /** An id that stays keeps its tag. */
  sync(ids: readonly string[]) {
    const last = this.tags;
    this.tags = new Map();
    for (const id of ids) {
      let tag = last.get(id);
      last.delete(id);
      if (!tag) {
        tag = document.createElement('div');
        tag.className = 'stage3d-tag';
        tag.hidden = true;
        this.host.append(tag);
      }
      this.tags.set(id, tag);
    }
    for (const tag of last.values()) tag.remove();
  }

  /** `onPart` picks the look of a name on a part. */
  private show(
    id: string,
    text: string,
    corner: { readonly left: number; readonly top: number },
    { quiet, onPart }: { quiet: boolean; onPart: boolean },
  ) {
    const tag = this.tags.get(id);
    if (!tag) return;
    if (tag.textContent !== text) tag.textContent = text;
    tag.hidden = false;
    tag.classList.toggle('is-quiet', quiet);
    tag.classList.toggle('is-centered', onPart);
    placeOnPixel(tag, corner.left, corner.top);
  }

  /**
   * A quiet name that would overlap another is replaced by its number. A name that the keys in the corner
   * would cover hangs right below them.
   */
  showFixtureNames(names: readonly FixtureName[]) {
    // Reading the size of the view would make the browser lay out in every frame.
    if (names.length === 0) return;
    const { keys } = this;
    const viewWidth = this.host.clientWidth;
    const keyBox: ScreenBox | null = keys && {
      left: keys.offsetLeft,
      right: keys.offsetLeft + keys.offsetWidth,
      top: keys.offsetTop,
      bottom: keys.offsetTop + keys.offsetHeight,
    };
    const boxOf = (name: FixtureName, text: string): ScreenBox => {
      const box = this.boxOver(name.id, text, name.at, viewWidth);
      if (!keyBox || !overlap(box, keyBox)) return box;
      const top = keyBox.bottom + UNDER_KEYS_PX;
      return { ...box, top, bottom: top + box.bottom - box.top };
    };
    const whole = names.map((name) => ({ name, box: boxOf(name, name.label) }));
    for (const { name, box } of whole) {
      const crowded =
        name.quiet && whole.some((other) => other.name !== name && overlap(box, other.box));
      const text = crowded && name.number !== null ? String(name.number) : name.label;
      this.show(name.id, text, boxOf(name, text), { quiet: name.quiet, onPart: false });
    }
  }

  /**
   * The full name where the lens is wide enough, else its number among the parts of that name, else nothing.
   */
  showPartNames(names: readonly PartName[]) {
    const viewWidth = this.host.clientWidth;
    for (const { id, name, sameNameIndex, lensPx, at, overGizmo, whole } of names) {
      const full = sameNameIndex !== null && sameNameIndex > 1 ? `${name} ${sameNameIndex}` : name;
      const text = whole ? full : shortName(full, sameNameIndex, lensPx);
      if (text && overGizmo) {
        const corner = this.boxOver(id, text, overGizmo, viewWidth);
        this.show(id, text, corner, { quiet: !whole, onPart: false });
      } else if (text && at) {
        const { width, height } = this.sizeOf(id, text, true);
        const corner = { left: at.x - width / 2, top: at.y - height / 2 };
        this.show(id, text, corner, { quiet: !whole, onPart: true });
      } else this.hide(id);
    }
  }

  /**
   * Centered above a point, but kept inside the sides of the view. The width of the view is read once for all
   * names, because reading it after a name has moved makes the browser lay out again.
   */
  private boxOver(id: string, text: string, at: ScreenPoint, viewWidth: number): ScreenBox {
    const { width, height } = this.sizeOf(id, text, false);
    const left = startInView(at.x - width / 2, width, at.x, viewWidth);
    const bottom = at.y - TAG_AIR_PX;
    return { left, right: left + width, top: bottom - height, bottom };
  }

  private sizeOf(id: string, text: string, onPart: boolean): { width: number; height: number } {
    const key = `${onPart}|${text}`;
    const known = this.sizes.get(key);
    const tag = this.tags.get(id);
    if (known || !tag) return known ?? { width: 0, height: 0 };
    tag.textContent = text;
    tag.classList.toggle('is-centered', onPart);
    tag.hidden = false;
    // `offsetWidth` rounds, which could cut the name at the edge of the view.
    const width = Math.ceil(tag.getBoundingClientRect().width);
    const size = { width, height: tag.offsetHeight };
    if (size.width > 0) this.sizes.set(key, size);
    return size;
  }

  /** Every text is measured again when it is next shown. */
  forgetSizes() {
    this.sizes.clear();
  }

  hide(id: string) {
    const tag = this.tags.get(id);
    if (tag) tag.hidden = true;
  }

  dispose() {
    this.sync([]);
  }
}

/** The full name if it fits, else its number among the parts of that name, else null. */
function shortName(name: string, sameNameIndex: number | null, widthPx: number): string | null {
  if (name.length * CHARACTER_PX + 8 <= widthPx) return name;
  const number = sameNameIndex === null ? null : String(sameNameIndex);
  return number && number.length * CHARACTER_PX + 4 <= widthPx ? number : null;
}
