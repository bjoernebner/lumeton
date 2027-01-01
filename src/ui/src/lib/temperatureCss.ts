import { hsCss } from './hsCss';

/** 30 degrees. The cold white lies opposite. */
const WARM_WHITE_HUE = 1 / 12;

/** Of both the warm and the cold white. */
const WHITE_SATURATION = 4 / 7;

/** The color the engine makes of it: warm white at 0, white at a half, cold white at 1. */
export function temperatureCss(temperature: number): string {
  // 0 at neutral, 1 or -1 at the ends.
  const offset = temperature * 2 - 1;
  return hsCss({
    hue: offset > 0 ? WARM_WHITE_HUE + 0.5 : WARM_WHITE_HUE,
    saturation: Math.min(1, Math.abs(offset)) * WHITE_SATURATION,
  });
}

/** From warm to cold, left to right. */
export function temperatureGradientCss(): string {
  return `linear-gradient(to right, ${temperatureCss(0)}, ${temperatureCss(0.5)}, ${temperatureCss(1)})`;
}
