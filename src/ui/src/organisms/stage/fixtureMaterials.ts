import * as THREE from 'three';
import type { LensEdge } from './stageLenses';

/** For a fixture without a type. */
export const GHOST_RADIUS_M = 0.15;
/** The symbol of an empty part. */
const SYMBOL_OPACITY = 0.3;

/**
 * Shared by all fixtures of one scene. What is drawn for the whole stage at once belongs to `StageLenses`,
 * `StageBeams` and `StageBoxes`.
 */
export class FixtureMaterials {
  readonly ghost = new THREE.MeshBasicMaterial({ wireframe: true, transparent: true });
  readonly hit = new THREE.MeshBasicMaterial({ visible: false });
  readonly emptyTexture = emptySymbol();
  readonly symbol: THREE.SpriteMaterial;
  /** A hexagon for a fixture without lamps, filled when the open group holds it. */
  readonly lamplessLine = lamplessSymbol(false);
  readonly lamplessFilled = lamplessSymbol(true);
  /** `fits` takes the color of the open group. */
  readonly lamplessColors: Readonly<Record<LensEdge, THREE.Color>>;
  readonly ghostBall = new THREE.SphereGeometry(GHOST_RADIUS_M, 12, 8);
  readonly unitBox = new THREE.BoxGeometry(1, 1, 1);

  constructor(colors: { ghost: string; ink: string; plain: string; unfit: string }) {
    this.ghost.color.set(colors.ghost);
    this.lamplessColors = {
      plain: new THREE.Color(colors.plain),
      picked: new THREE.Color(colors.ink),
      fits: new THREE.Color(colors.plain),
      unfit: new THREE.Color(colors.unfit),
    };
    this.symbol = new THREE.SpriteMaterial({
      map: this.emptyTexture,
      color: colors.ink,
      transparent: true,
      opacity: SYMBOL_OPACITY,
      depthWrite: false,
    });
  }

  dispose() {
    for (const value of Object.values(this)) {
      if (value instanceof THREE.BufferGeometry || value instanceof THREE.Material) value.dispose();
      if (value instanceof THREE.Texture) value.dispose();
    }
  }
}

/** A diamond with a dot for an empty part. White, so the material can tint it. */
function emptySymbol(): THREE.CanvasTexture {
  const canvas = document.createElement('canvas');
  canvas.width = canvas.height = 64;
  const ctx = canvas.getContext('2d');
  if (ctx) {
    ctx.strokeStyle = ctx.fillStyle = '#ffffff';
    ctx.lineWidth = 5;
    ctx.beginPath();
    ctx.moveTo(32, 5);
    ctx.lineTo(59, 32);
    ctx.lineTo(32, 59);
    ctx.lineTo(5, 32);
    ctx.closePath();
    ctx.stroke();
    ctx.beginPath();
    ctx.arc(32, 32, 6, 0, 2 * Math.PI);
    ctx.fill();
  }
  return new THREE.CanvasTexture(canvas);
}

/** A hexagon on its tip. White, so the material can tint it. */
function lamplessSymbol(filled: boolean): THREE.CanvasTexture {
  const canvas = document.createElement('canvas');
  canvas.width = canvas.height = 64;
  const ctx = canvas.getContext('2d');
  if (ctx) {
    ctx.strokeStyle = ctx.fillStyle = '#ffffff';
    ctx.lineWidth = 5;
    ctx.lineJoin = 'round';
    ctx.beginPath();
    for (let corner = 0; corner < 6; corner++) {
      const angle = (corner * Math.PI) / 3;
      ctx.lineTo(32 + 27 * Math.sin(angle), 32 - 27 * Math.cos(angle));
    }
    ctx.closePath();
    if (filled) ctx.fill();
    ctx.stroke();
  }
  return new THREE.CanvasTexture(canvas);
}
