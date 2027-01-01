import * as THREE from 'three';
import type { GoboImage } from '../../protocol/wireTypes';

/** In pixels. The engine uses the same size. */
const GOBO_SIDE = 64;
/** Where a picture is split into light and dark, of 255. */
const GOBO_THRESHOLD = 128;

/**
 * The gobo pictures as layers of one texture array, so all spots stay one draw call. A gobo without a picture
 * shows its number. Pictures are split hard into light and dark, because a gray or colored mask in a file
 * does not mean half light. Layers are never freed; a show has few gobos.
 */
export class GoboPictures {
  readonly uniform: { value: THREE.DataArrayTexture };
  /** The key is the PNG text, or `#` and the number. */
  private readonly layers = new Map<string, number>();
  private readonly reading = new Set<GoboImage>();
  /** A copy of every layer, because the array must be filled again when it grows. */
  private data = new Uint8Array(GOBO_SIDE * GOBO_SIDE);
  private count = 0;
  private disposed = false;
  private readonly onRead: () => void;

  constructor(onRead: () => void) {
    this.onRead = onRead;
    this.uniform = { value: GoboPictures.texture(this.data, 1) };
  }

  private static texture(data: Uint8Array, depth: number): THREE.DataArrayTexture {
    const texture = new THREE.DataArrayTexture(data, GOBO_SIDE, GOBO_SIDE, depth);
    texture.format = THREE.RedFormat;
    texture.magFilter = THREE.LinearFilter;
    texture.minFilter = THREE.LinearFilter;
    texture.needsUpdate = true;
    return texture;
  }

  /** -1 while the picture is still being read. */
  layerOf(image: GoboImage): number {
    const layer = this.layers.get(image);
    if (layer !== undefined) return layer;
    if (!this.reading.has(image)) {
      this.reading.add(image);
      void this.read(image);
    }
    return -1;
  }

  layerOfNumber(place: number): number {
    const key = `#${place}`;
    return this.layers.get(key) ?? this.add(key, numberPicture(place));
  }

  private async read(image: GoboImage) {
    let pixels: Uint8Array;
    try {
      pixels = await splitPicture(image);
    } catch {
      // The engine has checked the picture. If the browser cannot read it, the number stays.
      return;
    }
    if (this.disposed) return;
    this.add(image, pixels);
    this.onRead();
  }

  private add(key: string, pixels: Uint8Array): number {
    const layer = this.count++;
    const size = GOBO_SIDE * GOBO_SIDE;
    const depth = this.data.length / size;
    if (layer >= depth) {
      const grown = new Uint8Array(this.data.length * 2);
      grown.set(this.data);
      this.data = grown;
      this.uniform.value.dispose();
      this.uniform.value = GoboPictures.texture(grown, depth * 2);
    }
    this.data.set(pixels, layer * size);
    this.uniform.value.needsUpdate = true;
    this.layers.set(key, layer);
    return layer;
  }

  dispose() {
    this.disposed = true;
    this.uniform.value.dispose();
  }
}

/** 64 by 64 bytes, top row first: 255 where light passes, else 0. */
async function splitPicture(image: GoboImage): Promise<Uint8Array> {
  const png = Uint8Array.from(atob(image), (char) => char.charCodeAt(0));
  const bitmap = await createImageBitmap(new Blob([png], { type: 'image/png' }));
  const { canvas, context } = pictureCanvas();
  context.drawImage(bitmap, 0, 0, GOBO_SIDE, GOBO_SIDE);
  bitmap.close();
  return splitCanvas(canvas, context);
}

/** The number dark in an open disc, large enough to read on the floor. */
function numberPicture(place: number): Uint8Array {
  const { canvas, context } = pictureCanvas();
  context.fillStyle = '#fff';
  context.fillRect(0, 0, GOBO_SIDE, GOBO_SIDE);
  const text = String(place);
  context.font = `bold ${text.length > 1 ? 30 : 40}px sans-serif`;
  context.textAlign = 'center';
  context.textBaseline = 'middle';
  context.fillStyle = '#000';
  context.fillText(text, GOBO_SIDE / 2, GOBO_SIDE / 2 + 2);
  return splitCanvas(canvas, context);
}

function pictureCanvas() {
  const canvas = new OffscreenCanvas(GOBO_SIDE, GOBO_SIDE);
  const context = canvas.getContext('2d');
  if (!context) throw new Error('No 2D context for a gobo picture');
  return { canvas, context };
}

/** 64 by 64 bytes, top row first: 255 where the canvas is bright, else 0. */
function splitCanvas(canvas: OffscreenCanvas, context: OffscreenCanvasRenderingContext2D) {
  const rgba = context.getImageData(0, 0, canvas.width, canvas.height).data;
  const pixels = new Uint8Array(GOBO_SIDE * GOBO_SIDE);
  for (let i = 0; i < pixels.length; i++) {
    pixels[i] = (rgba[i * 4] ?? 0) >= GOBO_THRESHOLD ? 255 : 0;
  }
  return pixels;
}
