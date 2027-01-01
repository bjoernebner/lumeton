import { SettingSection } from '../../molecules/SettingSection';
import type {
  Capability,
  ChannelRange,
  FixtureType,
  Setting,
  TypeProblem,
} from '../../protocol/wireTypes';
import { capabilityOnCh, type AddressedCapability } from '../../show/capabilityEdits';
import { warnedCapabilityId, warningLines } from '../../show/fixtureWarnings';
import { commands } from '../../state/commands';
import { useEngineStore } from '../../state/connectedStores';
import { useGoboPictures } from '../../state/useShowViews';
import { ChRow, RangeRow } from './ChannelRows';
import { MixerFields } from './MixerFields';
import { MotionFields } from './MotionFields';
import { SettingsTable, type SettingMarkKind } from './SettingsTable';

/**
 * The fields of a capability of a fixture type. Every change sends the whole capability. Contradictions such
 * as a shared channel are kept and marked. `readOnly` is for library types.
 */
export function CapabilityFields({
  fixtureType,
  capability,
  readOnly = false,
}: {
  fixtureType: FixtureType;
  capability: Capability;
  readOnly?: boolean;
}) {
  const shared = {
    fixtureType,
    readOnly,
    onChange: (next: Capability) => commands.putCapability(fixtureType.id, next),
  };
  switch (capability.kind) {
    case 'virtualDimmer':
      return null;
    case 'colorMixer':
      return <MixerFields {...shared} capability={capability} />;
    case 'motion':
      return <MotionFields {...shared} capability={capability} />;
    default:
      return <AddressedFields {...shared} capability={capability} />;
  }
}

/** A plain spread would lose the type of `kind`. */
const withRange = <T extends { range: ChannelRange }>(capability: T, range: ChannelRange): T => ({
  ...capability,
  range,
});
const withSettings = <T extends { settings: Setting[] }>(
  capability: T,
  settings: Setting[],
): T => ({
  ...capability,
  settings,
});

/** For a capability with one address. */
function AddressedFields({
  fixtureType,
  capability,
  readOnly,
  onChange,
}: {
  fixtureType: FixtureType;
  capability: AddressedCapability;
  readOnly: boolean;
  onChange: (next: Capability) => void;
}) {
  const warnings = useEngineStore((s) => s.fixtureTypeWarnings);
  const pictures = useGoboPictures(fixtureType);
  const ch = 'range' in capability ? capability.range.ch : capability.ch;
  return (
    <>
      <SettingSection>
        <ChRow
          fixtureType={fixtureType}
          capabilityId={capability.id}
          ch={ch}
          readOnly={readOnly}
          onChange={(next) => onChange(capabilityOnCh(capability, next))}
        />
        {'range' in capability ? (
          <RangeRow
            range={capability.range}
            readOnly={readOnly}
            onChange={(range) => onChange(withRange(capability, range))}
          />
        ) : null}
      </SettingSection>
      <SettingsTable
        key={capability.id}
        fixtureType={fixtureType}
        capability={capability}
        settings={capability.settings}
        ch={ch}
        mark={markOf(capability.kind)}
        pictures={pictures}
        warning={warningLines(fixtureType, warnings, isSettingsOf(capability.id))}
        readOnly={readOnly}
        onChange={(settings) => onChange(withSettings(capability, settings))}
      />
    </>
  );
}

function markOf(kind: Capability['kind']): SettingMarkKind {
  switch (kind) {
    case 'colorWheel':
      return 'color';
    case 'gobo':
      return 'image';
    default:
      return 'dark';
  }
}

/** The warnings that belong to the settings and not to a channel. */
function isSettingsOf(capabilityId: string) {
  return (problem: TypeProblem) =>
    warnedCapabilityId(problem) === capabilityId &&
    (problem.kind === 'settingsOverlap' ||
      problem.kind === 'settingBackward' ||
      problem.kind === 'onOffWithoutBoth' ||
      problem.kind === 'wheelWithoutColors');
}
