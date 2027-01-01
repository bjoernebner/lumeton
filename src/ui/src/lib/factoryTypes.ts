import type { FactoryDevice, FactoryManufacturer, LibraryEntry } from '../protocol/wireTypes';
import { factoryTypeName } from './libraryTrees';
import { matchWords, searchWords } from './searchWords';

/**
 * A row of the factory fixture types: manufacturers open to devices, devices to modes. `depth` is the
 * indentation; `key` is also what `isOpen` gets.
 */
export type FactoryTypeRow =
  | {
      readonly kind: 'manufacturer';
      readonly key: string;
      readonly depth: number;
      readonly name: string;
      readonly open: boolean;
    }
  | {
      readonly kind: 'device';
      readonly key: string;
      readonly depth: number;
      readonly name: string;
      readonly open: boolean;
      /** Only for a search hit, which has no row of its manufacturer above it. */
      readonly manufacturer: string | null;
    }
  | {
      readonly kind: 'mode';
      readonly key: string;
      readonly depth: number;
      /** `14ch Single 8bit CMY Color` */
      readonly label: string;
      readonly entry: LibraryEntry;
    };

/** With a lowercase text per mode. */
export interface SearchedDevice {
  readonly manufacturer: string;
  readonly device: FactoryDevice;
  readonly modeTexts: readonly string[];
}

/** The names come from files, which have `_` in place of these: `LED Bar 240/8` is `LED Bar 240_8`. */
const NOT_IN_FILE_NAMES = /[\\/<>:"|?*]/g;

function byAlphabet(one: string, other: string): number {
  const [a, b] = [one.toLowerCase(), other.toLowerCase()];
  return a < b ? -1 : a > b ? 1 : 0;
}

/** By name, then by manufacturer. */
export function searchedDevices(manufacturers: readonly FactoryManufacturer[]): SearchedDevice[] {
  return manufacturers
    .flatMap(({ name: manufacturer, devices }) =>
      devices.map((device) => ({
        manufacturer,
        device,
        modeTexts: device.modes.map((mode) =>
          [manufacturer, device.name, mode.name].join(' ').toLowerCase(),
        ),
      })),
    )
    .sort(
      (one, other) =>
        byAlphabet(one.device.name, other.device.name) ||
        byAlphabet(one.manufacturer, other.manufacturer),
    );
}

/**
 * The devices with a mode that matches all words. Matches at the start of a word come first, so `robe` finds
 * Robe before Strobe.
 */
function hitsOf(devices: readonly SearchedDevice[], words: readonly string[]): SearchedDevice[] {
  const atWordStart: SearchedDevice[] = [];
  const inside: SearchedDevice[] = [];
  for (const searched of devices) {
    const matches = searched.modeTexts.map((text) => matchWords(words, text));
    if (matches.includes('atWordStart')) atWordStart.push(searched);
    else if (matches.includes('inside')) inside.push(searched);
  }
  return [...atWordStart, ...inside];
}

const manufacturerKey = (name: string) => `factoryManufacturer/${name}`;
const deviceKey = (manufacturer: string, device: FactoryDevice) =>
  `factoryDevice/${manufacturer}/${device.name}`;

function deviceRows(
  manufacturer: string,
  device: FactoryDevice,
  depth: number,
  isHit: boolean,
  isOpen: (key: string) => boolean,
): FactoryTypeRow[] {
  const key = deviceKey(manufacturer, device);
  const open = isOpen(key);
  const row: FactoryTypeRow = {
    kind: 'device',
    key,
    depth,
    name: device.name,
    open,
    manufacturer: isHit ? manufacturer : null,
  };
  return open ? [row, ...modeRows(manufacturer, device, depth + 1)] : [row];
}

function modeRows(manufacturer: string, device: FactoryDevice, depth: number): FactoryTypeRow[] {
  return device.modes.map((mode) => ({
    kind: 'mode',
    key: mode.id,
    depth,
    label: mode.name,
    entry: {
      id: mode.id,
      name: factoryTypeName(device, mode),
      kind: 'fixtureType',
      manufacturer,
      channelCount: mode.channelCount,
    },
  }));
}

/** The tree of manufacturers as far as it is open, or the hits of a search. */
export function factoryTypeRows(
  manufacturers: readonly FactoryManufacturer[],
  devices: readonly SearchedDevice[],
  search: string,
  isOpen: (key: string) => boolean,
): FactoryTypeRow[] {
  const words = searchWords(search.replace(NOT_IN_FILE_NAMES, '_'));
  if (words.length > 0) {
    return hitsOf(devices, words).flatMap(({ manufacturer, device }) =>
      deviceRows(manufacturer, device, 0, true, isOpen),
    );
  }
  return manufacturers.flatMap(({ name, devices: ofManufacturer }) => {
    const key = manufacturerKey(name);
    const open = isOpen(key);
    const row: FactoryTypeRow = { kind: 'manufacturer', key, depth: 0, name, open };
    return open
      ? [row, ...ofManufacturer.flatMap((device) => deviceRows(name, device, 1, false, isOpen))]
      : [row];
  });
}
