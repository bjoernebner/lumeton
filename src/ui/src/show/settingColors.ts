import type { CapabilityColor, MixerColor } from '../protocol/wireTypes';

/** The colors to choose from for a setting of a color wheel. */
export const WHEEL_COLORS: readonly { name: string; color: CapabilityColor }[] = [
  { name: 'white', color: { hue: 0, saturation: 0 } },
  { name: 'red', color: { hue: 0, saturation: 1 } },
  { name: 'orange', color: { hue: 30 / 360, saturation: 1 } },
  { name: 'yellow', color: { hue: 60 / 360, saturation: 1 } },
  { name: 'green', color: { hue: 120 / 360, saturation: 1 } },
  { name: 'cyan', color: { hue: 180 / 360, saturation: 1 } },
  { name: 'blue', color: { hue: 240 / 360, saturation: 1 } },
  { name: 'purple', color: { hue: 270 / 360, saturation: 1 } },
  { name: 'magenta', color: { hue: 300 / 360, saturation: 1 } },
  { name: 'pink', color: { hue: 330 / 360, saturation: 0.5 } },
];

/** With a tolerance, because the engine keeps fewer digits. */
export function sameColor(a: CapabilityColor | undefined, b: CapabilityColor): boolean {
  const near = (x: number, y: number) => Math.abs(x - y) < 1e-4;
  return a !== undefined && near(a.hue, b.hue) && near(a.saturation, b.saturation);
}

const MIXER_COLOR_HS: Record<MixerColor, CapabilityColor> = {
  red: { hue: 0, saturation: 1 },
  green: { hue: 120 / 360, saturation: 1 },
  blue: { hue: 240 / 360, saturation: 1 },
  cyan: { hue: 180 / 360, saturation: 1 },
  magenta: { hue: 300 / 360, saturation: 1 },
  yellow: { hue: 60 / 360, saturation: 1 },
  amber: { hue: 40 / 360, saturation: 1 },
  lime: { hue: 90 / 360, saturation: 1 },
  indigo: { hue: 265 / 360, saturation: 1 },
  blueGreen: { hue: 165 / 360, saturation: 1 },
  pink: { hue: 330 / 360, saturation: 0.5 },
  white: { hue: 0, saturation: 0 },
  warmWhite: { hue: 35 / 360, saturation: 0.3 },
  coldWhite: { hue: 210 / 360, saturation: 0.15 },
};

/** For the swatch beside its row. */
export function mixerColorHs(mixerColor: MixerColor): CapabilityColor {
  return MIXER_COLOR_HS[mixerColor];
}

/** `warm white` for `warmWhite`. */
export function mixerColorWord(mixerColor: MixerColor): string {
  return mixerColor.replace(/([A-Z])/g, ' $1').toLowerCase();
}
