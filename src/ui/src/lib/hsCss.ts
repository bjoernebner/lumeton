import type { ColorShares } from './readUnits';
import { byteOfShare, clamp01 } from './clamp';

/** At full value, each from 0 to 1. */
function hsToRgb({ hue, saturation }: ColorShares): { r: number; g: number; b: number } {
  const hh = ((hue % 1) + 1) % 1;
  const sat = clamp01(saturation);
  const i = Math.floor(hh * 6);
  const f = hh * 6 - i;
  const p = 1 - sat;
  const q = 1 - f * sat;
  const t = 1 - (1 - f) * sat;
  switch (i % 6) {
    case 0:
      return { r: 1, g: t, b: p };
    case 1:
      return { r: q, g: 1, b: p };
    case 2:
      return { r: p, g: 1, b: t };
    case 3:
      return { r: p, g: q, b: 1 };
    case 4:
      return { r: t, g: p, b: 1 };
    default:
      return { r: 1, g: p, b: q };
  }
}

export function hsCss(c: ColorShares): string {
  const { r, g, b } = hsToRgb(c);
  return `rgb(${byteOfShare(r)} ${byteOfShare(g)} ${byteOfShare(b)})`;
}

/** At full saturation. */
export function fullHueCss(degrees: number): string {
  return hsCss({ hue: degrees / 360, saturation: 1 });
}

/** For percents of saturation. `hue` is a share. */
export const saturationCss = (hue: number) => (percent: number) =>
  hsCss({ hue, saturation: percent / 100 });

/** Within each sixth of the circle the colors are linear in RGB, so stops at the sixths are exact. */
const HUE_SIXTHS = [0, 1, 2, 3, 4, 5, 6].map((k) => k / 6);

/** Every hue from left to right. */
export function hueGradientCss(saturation: number): string {
  const stops = HUE_SIXTHS.map((hue) => `${hsCss({ hue, saturation })} ${hue * 100}%`);
  return `linear-gradient(to right, ${stops.join(', ')})`;
}

/** From white to full saturation, bottom to top or left to right. */
export function saturationGradientCss(
  hue: number,
  direction: 'to top' | 'to right' = 'to top',
): string {
  return `linear-gradient(${direction}, ${hsCss({ hue, saturation: 0 })}, ${hsCss({ hue, saturation: 1 })})`;
}
