import type {
  Capability,
  Channels,
  FixtureType,
  FixtureTypeWarning,
  Setting,
} from '../protocol/wireTypes';
import { chFull, chOf, sameCh, settingsOf, usedSpans, wholeRange } from './fixtureParts';
import { warnedCapabilityId } from './fixtureWarnings';
import { WHEEL_COLORS } from './settingColors';

/** A Virtual Dimmer only comes with the color it dims. */
export type MadeKind = Exclude<Capability['kind'], 'virtualDimmer'>;

/** In the order of the type editor. */
export const CAPABILITY_KINDS: readonly MadeKind[] = [
  'dim',
  'onOff',
  'colorMixer',
  'colorWheel',
  'colorTemperature',
  'motion',
  'strobe',
  'gobo',
  'goboRotation',
  'prism',
  'focus',
  'zoom',
  'iris',
  'frost',
  'fog',
  'haze',
  'custom',
];

/** For the `Open` of a new color wheel. */
const WHITE = WHEEL_COLORS.find((item) => item.name === 'white')?.color;

/** The name a new setting gets. */
function settingProposal(capability: Capability): string {
  switch (capability.kind) {
    case 'colorWheel':
      return 'Color';
    case 'gobo':
      return 'Gobo';
    case 'prism':
      return 'Prism';
    default:
      return 'Value';
  }
}

/** In degrees, as most moving heads have it. */
const PAN_DEG = 270;
const TILT_DEG = 135;

const goesDark = (capability: Capability) => settingsOf(capability).some((setting) => setting.dark);

function newVirtualDimmer(partId: string | null, id: () => string): Capability {
  return { id: id(), ...(partId ? { partId } : {}), kind: 'virtualDimmer' };
}

/**
 * A new capability with 8 bit channels counted from 1; the engine moves them to free channels. A color mixer
 * or a color wheel brings a Virtual Dimmer if nothing dims its part yet, and the wheel then a dark setting. The
 * requested capability comes first in the list.
 */
export function newCapability(
  kind: MadeKind,
  fixtureType: FixtureType,
  partId: string | null,
  id: () => string,
): Capability[] {
  let channels = 0;
  const channel = (): Channels => {
    channels += 1;
    return { coarse: channels };
  };
  const base = { id: id(), ...(partId ? { partId } : {}) };
  const settings: Setting[] = [];
  const here = fixtureType.capabilities.filter((item) => (item.partId ?? null) === partId);
  const hasDim = here.some((item) => item.kind === 'dim' || item.kind === 'onOff');
  const dimmers = here.filter((item) => item.kind === 'virtualDimmer').length;
  const mixers = here.filter((item) => item.kind === 'colorMixer').length;
  const darkWheels = here.filter((item) => item.kind === 'colorWheel' && goesDark(item)).length;
  // The Virtual Dimmer of a mixer also dims a wheel in its part, but not a second mixer.
  const isDimmed = hasDim || (kind === 'colorWheel' && dimmers > 0 && mixers > 0);
  const body = ((): Capability => {
    switch (kind) {
      case 'onOff': {
        const ch = channel();
        const full = chFull(ch);
        return {
          ...base,
          kind,
          ch,
          settings: [
            { name: 'Off', dmxFrom: 0, dmxTo: 0, dark: true },
            { name: 'On', dmxFrom: full, dmxTo: full },
          ],
        };
      }
      case 'colorMixer':
        return {
          ...base,
          kind: 'colorMixer',
          colorSpace: 'rgb',
          ranges: {
            red: wholeRange(channel()),
            green: wholeRange(channel()),
            blue: wholeRange(channel()),
          },
        };
      case 'colorWheel': {
        const ch = channel();
        const open = { name: 'Open', dmxFrom: isDimmed ? 0 : 1, dmxTo: chFull(ch) };
        const off = { name: 'Off', dmxFrom: 0, dmxTo: 0, dark: true };
        return {
          ...base,
          kind,
          ch,
          settings: [...(isDimmed ? [] : [off]), WHITE ? { ...open, color: WHITE } : open],
        };
      }
      case 'motion':
        return {
          ...base,
          kind,
          pan: { range: wholeRange(channel()), fromDeg: -PAN_DEG, toDeg: PAN_DEG },
          tilt: { range: wholeRange(channel()), fromDeg: -TILT_DEG, toDeg: TILT_DEG },
        };
      case 'custom':
        return { ...base, kind, name: 'Custom', range: wholeRange(channel()), settings };
      default:
        return { ...base, kind, range: wholeRange(channel()), settings };
    }
  })();
  // A Virtual Dimmer dims only one color, so one without any takes the new one.
  const isColor = body.kind === 'colorMixer' || body.kind === 'colorWheel';
  const hasFreeDimmer = dimmers > mixers + darkWheels;
  return isColor && !isDimmed && !hasFreeDimmer ? [body, newVirtualDimmer(partId, id)] : [body];
}

/**
 * The Virtual Dimmer a color wheel brings with its first dark setting. Null if something dims the wheel, by the
 * `warnings` of the engine, or if its part has a Virtual Dimmer without a color.
 */
export function dimmerOfDarkWheel(
  fixtureType: FixtureType,
  before: Capability,
  after: Capability,
  warnings: readonly FixtureTypeWarning[],
  id: () => string,
): Capability | null {
  if (after.kind !== 'colorWheel' || goesDark(before) || !goesDark(after)) return null;
  const warned = (kind: FixtureTypeWarning['problem']['kind']) =>
    warnings
      .filter((item) => item.fixtureTypeId === fixtureType.id && item.problem.kind === kind)
      .map((item) => warnedCapabilityId(item.problem));
  if (!warned('colorWithoutDim').includes(after.id)) return null;
  const free = warned('virtualDimmerWithoutColor');
  const hasFreeDimmer = fixtureType.capabilities.some(
    (item) => item.partId === after.partId && free.includes(item.id),
  );
  return hasFreeDimmer ? null : newVirtualDimmer(after.partId ?? null, id);
}

/**
 * A new setting on a free stretch of the address, after the last setting if possible. Without a free one it
 * gets a single value at the top, which the engine reports as an overlap.
 */
export function newSetting(fixtureType: FixtureType, capability: Capability): Setting | null {
  const ch = chOf(capability);
  if (!ch) return null;
  const taken = [
    ...fixtureType.capabilities
      .filter((item) => item.id !== capability.id)
      .flatMap(usedSpans)
      .filter((span) => sameCh(span.ch, ch) || span.ch.coarse === ch.coarse),
    ...settingsOf(capability).map((setting) => ({
      dmxFrom: setting.dmxFrom,
      dmxTo: setting.dmxTo,
    })),
  ].sort((a, b) => a.dmxFrom - b.dmxFrom);
  const full = chFull(ch);
  const free: { dmxFrom: number; dmxTo: number }[] = [];
  let from = 0;
  for (const span of taken) {
    if (span.dmxFrom > from) free.push({ dmxFrom: from, dmxTo: span.dmxFrom - 1 });
    from = Math.max(from, span.dmxTo + 1);
  }
  if (from <= full) free.push({ dmxFrom: from, dmxTo: full });
  const last = Math.max(-1, ...settingsOf(capability).map((setting) => setting.dmxTo));
  const stretch = free.find((item) => item.dmxFrom > last) ?? free[0];
  const name = settingProposal(capability);
  return stretch ? { name, ...stretch } : { name, dmxFrom: full, dmxTo: full };
}
