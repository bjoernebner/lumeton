import type { FixtureType } from '../protocol/wireTypes';
import { channelsOf, chBytes, chOf, pieceText, settingsOf, usedSpans } from './fixtureParts';
import { sceneSettings, sentValue, settingOfValue } from './sceneSettings';

/**
 * What a type expects its fixtures to do while a channel sends `value`: a setting, otherwise the capability,
 * mixer color or axis that plays there. Null where the type knows nothing. A finer byte always belongs to its
 * whole address.
 */
export function expectedAt(
  fixtureType: FixtureType,
  channel: number,
  value: number,
): string | null {
  const here = fixtureType.capabilities.filter((item) => channelsOf(item).includes(channel));
  const setting = settingOfValue(
    here.filter((item) => chOf(item)?.coarse === channel).flatMap(sceneSettings),
    value,
  );
  if (setting) {
    return setting.number === undefined ? setting.name : `${setting.name} ${setting.number}`;
  }
  const playing = here.find((capability) =>
    usedSpans(capability).some(({ ch, setting: named, dmxFrom, dmxTo }) => {
      if (named || ch.coarse !== channel) return false;
      const perStep = 256 ** (chBytes(ch).length - 1);
      return value >= Math.floor(dmxFrom / perStep) && value <= Math.floor(dmxTo / perStep);
    }),
  );
  const finer = here.find((capability) => {
    const addresses = [chOf(capability), ...usedSpans(capability).map((span) => span.ch)];
    return addresses.some((ch) => ch?.fine === channel || ch?.micro === channel);
  });
  const found = playing ?? finer;
  return found ? pieceText(fixtureType, found, channel) : null;
}

/**
 * What the Dims of the type send at full, by channel. Must match what the engine sends while a channel is
 * tested. `silentIds` are the capabilities that do not play. A Virtual Dimmer has no channel.
 */
export function fullDimBytes(
  fixtureType: FixtureType,
  silentIds: ReadonlySet<string>,
): ReadonlyMap<number, number> {
  const bytes = new Map<number, number>();
  for (const capability of fixtureType.capabilities) {
    if (silentIds.has(capability.id)) continue;
    const light =
      capability.kind === 'onOff'
        ? settingsOf(capability).find((setting) => !setting.dark)
        : undefined;
    const full =
      capability.kind === 'dim' ? capability.range.dmxTo : light ? sentValue(light) : null;
    const ch = chOf(capability);
    if (full === null || !ch) continue;
    const channels = chBytes(ch);
    channels.forEach((channel, index) => {
      bytes.set(channel, Math.floor(full / 256 ** (channels.length - 1 - index)) % 256);
    });
  }
  return bytes;
}
