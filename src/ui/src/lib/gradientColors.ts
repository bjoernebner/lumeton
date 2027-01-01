import type { GradientStop } from '../protocol/wireTypes';
import { hsCss } from './hsCss';
import { percentOfShare, type ColorShares } from './readUnits';

/** At full brightness, each from 0 to 1. */
function light({ hue, saturation }: ColorShares): [number, number, number] {
  const channel = (offset: number) => {
    const sector = (offset + hue * 6) % 6;
    return 1 - saturation * Math.min(1, Math.max(0, Math.min(sector, 4 - sector)));
  };
  return [channel(5), channel(3), channel(1)];
}

/** Drops the brightness. */
function colorOfLight(red: number, green: number, blue: number): ColorShares {
  const max = Math.max(red, green, blue);
  const delta = max - Math.min(red, green, blue);
  if (delta <= 0) return { hue: 0, saturation: 0 };
  let sector = (red - green) / delta + 4;
  if (max === red) sector = ((green - blue) / delta + 6) % 6;
  else if (max === green) sector = (blue - red) / delta + 2;
  return { hue: sector / 6, saturation: delta / max };
}

/** Mixes as light does. Must match `Color::mix_toward` in the engine. */
function mixToward(from: ColorShares, toward: ColorShares, amount: number): ColorShares {
  if (amount <= 0) return from;
  if (amount >= 1) return toward;
  const [red, green, blue] = light(from);
  const [toRed, toGreen, toBlue] = light(toward);
  const mix = (a: number, b: number) => a + amount * (b - a);
  return colorOfLight(mix(red, toRed), mix(green, toGreen), mix(blue, toBlue));
}

/** As the engine's Gradient computes it: the end colors outside the stops, the later stop on a hard edge. */
export function gradientColorAt(stops: readonly GradientStop[], position: number): ColorShares {
  const first = stops[0];
  if (!first) return { hue: 0, saturation: 0 };
  if (position < first.position) return first;
  for (let index = 1; index < stops.length; index++) {
    const before = stops[index - 1];
    const after = stops[index];
    if (!before || !after) break;
    if (position < after.position) {
      const amount = (position - before.position) / (after.position - before.position);
      return mixToward(before, after, amount);
    }
  }
  return stops[stops.length - 1] ?? first;
}

/** Enough that no steps are visible. */
const SAMPLES_PER_SPAN = 12;

/** A CSS gradient from left to right. */
export function gradientCss(stops: readonly GradientStop[]): string {
  const points: string[] = [];
  stops.forEach((stop, index) => {
    points.push(`${hsCss(stop)} ${percentOfShare(stop.position)}%`);
    const next = stops[index + 1];
    if (!next || next.position === stop.position) return;
    for (let k = 1; k < SAMPLES_PER_SPAN; k++) {
      const position = stop.position + ((next.position - stop.position) * k) / SAMPLES_PER_SPAN;
      points.push(`${hsCss(gradientColorAt(stops, position))} ${percentOfShare(position)}%`);
    }
  });
  return `linear-gradient(to right, ${points.join(', ')})`;
}
