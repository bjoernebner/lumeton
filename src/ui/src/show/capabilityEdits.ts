import type {
  Capability,
  ChannelRange,
  Channels,
  MotionAxis,
  Setting,
} from '../protocol/wireTypes';
import { chBytes } from './fixtureParts';

/** A capability whose settings all lie on one address. */
export type AddressedCapability = Extract<Capability, { settings: Setting[] }>;

/**
 * Converts a DMX value to another resolution. The start of a range gets 0 in the new bytes and the end 255,
 * so `0 to 255` becomes `0 to 65535` and back.
 */
function rescaled(value: number, before: number, after: number, end: boolean): number {
  const fine = 256 ** Math.max(0, after - before);
  const coarse = 256 ** Math.max(0, before - after);
  return Math.floor(value / coarse) * fine + (end ? fine - 1 : 0);
}

function stretchOnCh<T extends { dmxFrom: number; dmxTo: number }>(
  stretch: T,
  before: Channels,
  after: Channels,
): T {
  const from = chBytes(before).length;
  const to = chBytes(after).length;
  if (from === to) return stretch;
  const reversed = stretch.dmxFrom > stretch.dmxTo;
  return {
    ...stretch,
    dmxFrom: rescaled(stretch.dmxFrom, from, to, reversed),
    dmxTo: rescaled(stretch.dmxTo, from, to, !reversed),
  };
}

export function rangeOnCh(range: ChannelRange, ch: Channels): ChannelRange {
  return { ...stretchOnCh(range, range.ch, ch), ch };
}

/** With its range and settings. */
export function capabilityOnCh(capability: AddressedCapability, ch: Channels): Capability {
  const settingsFrom = (before: Channels) =>
    capability.settings.map((setting) => stretchOnCh(setting, before, ch));
  return 'range' in capability
    ? {
        ...capability,
        range: rangeOnCh(capability.range, ch),
        settings: settingsFrom(capability.range.ch),
      }
    : { ...capability, ch, settings: settingsFrom(capability.ch) };
}

/** Without a fine byte the micro byte goes too. */
export function chWith(
  ch: Channels,
  byte: 'coarse' | 'fine' | 'micro',
  channel: number | null,
): Channels {
  const { coarse, fine, micro }: Record<typeof byte, number | undefined> = {
    coarse: ch.coarse,
    fine: ch.fine,
    micro: ch.micro,
    [byte]: channel ?? undefined,
  };
  return {
    coarse: coarse ?? ch.coarse,
    ...(fine === undefined ? {} : { fine }),
    ...(fine === undefined || micro === undefined ? {} : { micro }),
  };
}

/** In degrees, or null if unknown. */
export function travelOf({ fromDeg, toDeg }: MotionAxis): number | null {
  return fromDeg === undefined || toDeg === undefined ? null : Math.abs(toDeg - fromDeg);
}

/** Keeps the middle and the direction of the axis. Null removes the degrees, so the head stays at home. */
export function withTravel(axis: MotionAxis, travel: number | null): MotionAxis {
  const { fromDeg = 0, toDeg = 0, ...rest } = axis;
  if (travel === null) return rest;
  const known = travelOf(axis) !== null;
  const middle = known ? (fromDeg + toDeg) / 2 : 0;
  const half = (Math.abs(travel) / 2) * (known && toDeg < fromDeg ? -1 : 1);
  return { ...rest, fromDeg: middle - half, toDeg: middle + half };
}
