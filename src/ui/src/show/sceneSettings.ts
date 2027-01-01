import type { Capability, Setting } from '../protocol/wireTypes';
import { chBytes, chOf, settingNumbers, settingsOf } from './fixtureParts';

/** A setting in the coarse byte of its address, because a scene value is one byte. */
export interface SceneSetting {
  readonly index: number;
  readonly name: string;
  /** Tells settings of the same name apart. */
  readonly number: number | undefined;
  readonly from: number;
  readonly to: number;
  readonly sends: number;
  readonly setting: Setting;
}

/** The middle, because a wheel trembles at the edge of a position. Must match the engine. */
export function sentValue({ dmxFrom, dmxTo }: Setting): number {
  return dmxFrom + Math.floor((dmxTo - dmxFrom) / 2);
}

/** Sorted by value. */
export function sceneSettings(capability: Capability): SceneSetting[] {
  const ch = chOf(capability);
  if (!ch) return [];
  const coarse = (value: number) => Math.floor(value / 256 ** (chBytes(ch).length - 1));
  const settings = settingsOf(capability);
  const numbers = settingNumbers(settings);
  return settings
    .map((setting, index) => ({
      index,
      name: setting.name,
      number: numbers.get(index),
      from: coarse(setting.dmxFrom),
      to: coarse(setting.dmxTo),
      sends: coarse(sentValue(setting)),
      setting,
    }))
    .sort((a, b) => a.from - b.from);
}

/** The narrowest setting around the value, if any. */
export function settingOfValue(
  settings: readonly SceneSetting[],
  value: number,
): SceneSetting | undefined {
  return settings
    .filter((item) => value >= item.from && value <= item.to)
    .toSorted((a, b) => a.to - a.from - (b.to - b.from))[0];
}
