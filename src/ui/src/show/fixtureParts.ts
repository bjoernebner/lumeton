import type {
  Capability,
  ChannelRange,
  Channels,
  FixturePart,
  FixtureType,
  MixerColor,
  Setting,
} from '../protocol/wireTypes';
import { siblingNumbers } from '../lib/siblingNames';
import { mixerColorWord } from './settingColors';

/** The type is the root of its parts. */
export type PartTree = FixtureType | FixturePart;

/** The kind of group that holds a capability. `fixture` is everything a Generic or Scene group plays. */
export type HeldBy = 'dim' | 'color' | 'motion' | 'fixture';

type DimKind = 'dim' | 'onOff' | 'virtualDimmer';
type ColorKind = 'colorMixer' | 'colorWheel' | 'colorTemperature';

export type MixedCapability = Extract<Capability, { kind: DimKind | ColorKind | 'motion' }>;

export function heldBy(capability: Capability): HeldBy {
  return groupKindOf(capability.kind);
}

export function groupKindOf(kind: Capability['kind']): HeldBy {
  switch (kind) {
    case 'dim':
    case 'onOff':
    case 'virtualDimmer':
      return 'dim';
    case 'colorMixer':
    case 'colorWheel':
    case 'colorTemperature':
      return 'color';
    case 'motion':
      return 'motion';
    default:
      return 'fixture';
  }
}

export function isMixed(capability: Capability): capability is MixedCapability {
  return heldBy(capability) !== 'fixture';
}

/** In the order of the type. */
export function mixedOf(fixtureType: FixtureType): MixedCapability[] {
  return fixtureType.capabilities.filter(isMixed);
}

export function channelCountOf(fixtureType: FixtureType): number {
  return fixtureType.defaults.length;
}

/** `null` is the type itself. */
export function mixedInPart(
  mixed: readonly MixedCapability[],
  partId: string | null,
): MixedCapability[] {
  return mixed.filter((item) => (item.partId ?? null) === partId);
}

function partIdOf(tree: PartTree, fixtureType: FixtureType): string | null {
  return tree === fixtureType ? null : tree.id;
}

/** Without those of nested parts. Dim, Color and Motion come first. */
export function capabilitiesIn(fixtureType: FixtureType, tree: PartTree): Capability[] {
  const partId = partIdOf(tree, fixtureType);
  const here = fixtureType.capabilities.filter((item) => (item.partId ?? null) === partId);
  return [...here.filter(isMixed), ...here.filter((item) => !isMixed(item))];
}

export function findPart(tree: PartTree, partId: string): FixturePart | null {
  for (const part of tree.parts) {
    if (part.id === partId) return part;
    const nested = findPart(part, partId);
    if (nested) return nested;
  }
  return null;
}

/** The part itself comes last. Null when it is not inside. */
export function pathToPart(tree: PartTree, partId: string): FixturePart[] | null {
  for (const part of tree.parts) {
    if (part.id === partId) return [part];
    const below = pathToPart(part, partId);
    if (below) return [part, ...below];
  }
  return null;
}

export function findCapability(
  fixtureType: FixtureType,
  capabilityId: string | undefined,
): Capability | null {
  return fixtureType.capabilities.find((item) => item.id === capabilityId) ?? null;
}

export const KIND_LABELS: Record<Capability['kind'], string> = {
  dim: 'Dim',
  onOff: 'On/Off',
  virtualDimmer: 'Virtual Dimmer',
  colorMixer: 'Color Mixer',
  colorWheel: 'Color Wheel',
  colorTemperature: 'Color Temperature',
  motion: 'Motion',
  strobe: 'Strobe',
  gobo: 'Gobo',
  goboRotation: 'Gobo Rotation',
  prism: 'Prism',
  focus: 'Focus',
  zoom: 'Zoom',
  iris: 'Iris',
  frost: 'Frost',
  fog: 'Fog',
  haze: 'Haze',
  custom: 'Custom',
};

/** A Custom one by its name, any other by its kind. `capabilityNumbers` tells several of one kind apart. */
export function capabilityLabel(capability: Capability): string {
  return capability.kind === 'custom' ? capability.name : KIND_LABELS[capability.kind];
}

/** The number after a repeated name within a part: `Gobo` and `Gobo 2`. */
export function capabilityNumbers(fixtureType: FixtureType): ReadonlyMap<string, number> {
  return siblingNumbers(
    fixtureType.capabilities.map((capability) => ({
      id: capability.id,
      name: `${capability.partId ?? ''}\n${capabilityLabel(capability)}`,
      kind: capability.kind,
    })),
    (sibling) => sibling.kind,
  );
}

/** With its number: `Gobo 2`. */
export function capabilityText(fixtureType: FixtureType, capability: Capability): string {
  const number = capabilityNumbers(fixtureType).get(capability.id);
  const label = capabilityLabel(capability);
  return number === undefined ? label : `${label} ${number}`;
}

/** Coarse first. */
export function chBytes(ch: Channels): number[] {
  return [
    ch.coarse,
    ...(ch.fine === undefined ? [] : [ch.fine]),
    ...(ch.micro === undefined ? [] : [ch.micro]),
  ];
}

function capitalized(word: string): string {
  return word.charAt(0).toUpperCase() + word.slice(1);
}

/** The color of a mixer (`Red`), the axis of a Motion (`Pan`), or the capability itself. */
export function pieceText(
  fixtureType: FixtureType,
  capability: Capability,
  channel: number,
): string {
  if (capability.kind === 'colorMixer') {
    const found = Object.entries(capability.ranges).find(([, range]) =>
      chBytes(range.ch).includes(channel),
    );
    if (found) return capitalized(mixerColorWord(found[0] as keyof typeof capability.ranges));
  }
  if (capability.kind === 'motion') {
    if (capability.pan && chBytes(capability.pan.range.ch).includes(channel)) return 'Pan';
    if (capability.tilt && chBytes(capability.tilt.range.ch).includes(channel)) return 'Tilt';
  }
  return capabilityText(fixtureType, capability);
}

/** 255, 65535 or 16777215. */
export function chFull(ch: Channels): number {
  return 256 ** chBytes(ch).length - 1;
}

export function sameCh(a: Channels, b: Channels): boolean {
  return a.coarse === b.coarse && a.fine === b.fine && a.micro === b.micro;
}

export function wholeRange(ch: Channels): ChannelRange {
  return { ch, dmxFrom: 0, dmxTo: chFull(ch) };
}

const NO_SETTINGS: readonly Setting[] = [];

/** Empty for a mixer, a Motion and a Virtual Dimmer. */
export function settingsOf(capability: Capability): readonly Setting[] {
  return 'settings' in capability ? capability.settings : NO_SETTINGS;
}

/** The address on which the settings lie. Null for a mixer, a Motion and a Virtual Dimmer. */
export function chOf(capability: Capability): Channels | null {
  if ('range' in capability) return capability.range.ch;
  if ('ch' in capability) return capability.ch;
  return null;
}

/** With a label for each. */
function rangesOf(
  capability: Capability,
): { name: string; mixerColor?: MixerColor; range: ChannelRange }[] {
  switch (capability.kind) {
    case 'colorMixer':
      return Object.entries(capability.ranges).map(([mixerColor, range]) => ({
        name: mixerColor,
        mixerColor: mixerColor as MixerColor,
        range,
      }));
    case 'motion':
      return [
        ...(capability.pan ? [{ name: 'Pan', range: capability.pan.range }] : []),
        ...(capability.tilt ? [{ name: 'Tilt', range: capability.tilt.range }] : []),
      ];
    default:
      return 'range' in capability
        ? [{ name: capabilityLabel(capability), range: capability.range }]
        : [];
  }
}

/** DMX values that a capability uses on an address. */
export interface UsedSpan {
  readonly ch: Channels;
  readonly name: string;
  /** The smaller value first. */
  readonly dmxFrom: number;
  readonly dmxTo: number;
  /** For a color mixer. */
  readonly mixerColor?: MixerColor;
  readonly setting?: Setting;
}

/** Must match what the engine counts. */
export function usedSpans(capability: Capability): UsedSpan[] {
  const spans: UsedSpan[] = rangesOf(capability).map(({ name, mixerColor, range }) => ({
    ch: range.ch,
    name,
    dmxFrom: Math.min(range.dmxFrom, range.dmxTo),
    dmxTo: Math.max(range.dmxFrom, range.dmxTo),
    ...(mixerColor ? { mixerColor } : {}),
  }));
  const ch = chOf(capability);
  if (ch) {
    for (const setting of settingsOf(capability)) {
      spans.push({
        ch,
        name: setting.name,
        dmxFrom: setting.dmxFrom,
        dmxTo: setting.dmxTo,
        setting,
      });
    }
  }
  return spans;
}

/** The number after a repeated name, by index: `Open` and `Open 2`. */
export function settingNumbers(settings: readonly Setting[]): ReadonlyMap<number, number> {
  const numbers = siblingNumbers(
    settings.map((setting, index) => ({ id: String(index), name: setting.name })),
  );
  return new Map([...numbers].map(([index, number]) => [Number(index), number]));
}

/** Each once, in order. Empty for a Virtual Dimmer. */
export function channelsOf(capability: Capability): number[] {
  const channels = new Set(usedSpans(capability).flatMap((span) => chBytes(span.ch)));
  if ('ch' in capability) for (const channel of chBytes(capability.ch)) channels.add(channel);
  return [...channels].sort((a, b) => a - b);
}

/** By capability id; null for the type itself. */
export function partsOfCapabilities(fixtureType: FixtureType): Map<string, FixturePart | null> {
  const parts = new Map<string, FixturePart | null>();
  for (const capability of fixtureType.capabilities) {
    parts.set(capability.id, capability.partId ? findPart(fixtureType, capability.partId) : null);
  }
  return parts;
}

/** The number after a repeated name among siblings: `Pixel` and `Pixel 2`. */
export function partNameNumbers(tree: PartTree): Map<string, number> {
  const numbers = new Map<string, number>();
  const visit = (parent: PartTree) => {
    for (const [id, number] of siblingNumbers(parent.parts)) numbers.set(id, number);
    parent.parts.forEach(visit);
  };
  visit(tree);
  return numbers;
}

/** Includes the part itself. */
export function partIdsUnder(part: FixturePart): Set<string> {
  const ids = new Set<string>([part.id]);
  for (const child of part.parts) for (const id of partIdsUnder(child)) ids.add(id);
  return ids;
}
