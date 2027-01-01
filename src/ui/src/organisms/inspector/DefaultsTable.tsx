import { useEffect, useRef, useState } from 'react';
import { HoldSlider } from '../../atoms/HoldSlider';
import { NumberField } from '../../molecules/NumberField';
import { SettingSection } from '../../molecules/SettingSection';
import type { FixtureType, TestedChannel } from '../../protocol/wireTypes';
import { expectedAt, fullDimBytes } from '../../show/channelTest';
import { warnedCapabilityId } from '../../show/fixtureWarnings';
import { commands } from '../../state/commands';
import { useEngineStore } from '../../state/connectedStores';
import { sendConsole, trySendConsole } from '../../state/connection';
import { useActiveStage } from '../../state/useShowViews';

const MAX_DMX = 255;

/** Stands for a value the type knows nothing about: an en dash. */
const UNKNOWN = '\u2013';

/**
 * Holds one channel at a value on every fixture of the type. The engine lets go when the client goes away;
 * this lets go when the table does.
 */
function useChannelTest(fixtureTypeId: string) {
  const [tested, setTested] = useState<TestedChannel | null>(null);
  const holding = useRef(false);
  const letGo = () => {
    if (!holding.current) return;
    holding.current = false;
    sendConsole({ kind: 'channelTest', tested: null });
    setTested(null);
  };
  /** Returns false when the lock has stopped it. */
  const hold = (channel: number, value: number) => {
    const next: TestedChannel = { fixtureTypeId, channel, value };
    if (!trySendConsole({ kind: 'channelTest', tested: next })) return false;
    holding.current = true;
    setTested(next);
    return true;
  };
  useEffect(
    () => () => {
      if (holding.current) sendConsole({ kind: 'channelTest', tested: null });
      holding.current = false;
    },
    [],
  );
  return { tested, hold, letGo };
}

/**
 * Every channel of a type from channel 1: what it sends while nothing plays it, and beside it a track to try
 * it on the fixtures of the type. The track is there only with such a fixture on the stage that plays. Mount
 * it anew for another type, so a test never goes on.
 */
export function DefaultsTable({
  fixtureType,
  readOnly = false,
}: {
  fixtureType: FixtureType;
  readOnly?: boolean;
}) {
  const { defaults } = fixtureType;
  const { fixtures } = useActiveStage();
  const tests = !readOnly && fixtures.some((item) => item.fixtureTypeId === fixtureType.id);
  const warnings = useEngineStore((s) => s.fixtureTypeWarnings);
  const { tested, hold, letGo } = useChannelTest(fixtureType.id);
  if (defaults.length === 0) return null;

  const silentIds = warnings
    .filter((item) => item.fixtureTypeId === fixtureType.id && item.stopsPlay)
    .flatMap((item) => warnedCapabilityId(item.problem) ?? []);
  const full = tested && fullDimBytes(fixtureType, new Set(silentIds));
  const sent = (channel: number) =>
    tested?.channel === channel ? tested.value : (full?.get(channel) ?? null);

  return (
    <SettingSection
      head={
        <span className="type-default">
          <span className="type-default-head-channel">ch</span>
          <span
            className="type-default-head-value"
            title="What the channel sends while no capability and no scene plays it"
          >
            default
          </span>
          {tests ? (
            <span title="Goes to every fixture of the type on this stage while it is held, with every Dim full. The default stays.">
              test
            </span>
          ) : null}
        </span>
      }
    >
      <ol className="type-defaults" aria-label="Defaults">
        {defaults.map((value, index) => {
          const channel = index + 1;
          return (
            <li key={channel} className="type-default">
              <span className="type-default-channel">{channel}</span>
              {readOnly ? (
                <span className="type-default-value">{value}</span>
              ) : (
                <NumberField
                  value={value}
                  min={0}
                  max={MAX_DMX}
                  ariaLabel={`Default of channel ${channel}`}
                  onChange={(next) => commands.setChannelDefault(fixtureType.id, channel, next)}
                />
              )}
              {tests ? (
                <HoldSlider
                  value={sent(channel)}
                  max={MAX_DMX}
                  readout={
                    tested?.channel === channel
                      ? `${tested.value}  ${expectedAt(fixtureType, channel, tested.value) ?? UNKNOWN}`
                      : null
                  }
                  ariaLabel={`Test of channel ${channel}`}
                  onHold={(next) => hold(channel, next)}
                  onLetGo={letGo}
                />
              ) : null}
            </li>
          );
        })}
      </ol>
    </SettingSection>
  );
}
