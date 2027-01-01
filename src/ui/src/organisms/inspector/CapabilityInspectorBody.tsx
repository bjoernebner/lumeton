import { SettingRow } from '../../atoms/SettingRow';
import { SettingText } from '../../atoms/SettingText';
import { fixtureLabel, groupsHolding } from '../../show/fixtureDisplay';
import { SettingSection } from '../../molecules/SettingSection';
import type { CapabilityInstance, Fixture, FixtureType } from '../../protocol/wireTypes';
import { channelsOf, findCapability } from '../../show/fixtureParts';
import { numberSpan } from '../../show/typeTree';
import { useEngineStore } from '../../state/connectedStores';
import { useActiveStage, useAllGroups } from '../../state/useShowViews';
import { InGroupsBlock } from './InGroupsBlock';

/** A capability of a fixture on the stage: its fixture, its addresses and its groups. */
export function CapabilityInspectorBody({
  fixture,
  fixtureType,
  capability,
}: {
  fixture: Fixture;
  fixtureType: FixtureType;
  capability: CapabilityInstance;
}) {
  const stage = useActiveStage();
  const groups = useAllGroups();
  const groupsOnStages = useEngineStore((s) => s.groupsOnStages);
  const played = findCapability(fixtureType, capability.capabilityId);
  const addresses = (played ? channelsOf(played) : []).map(
    (channel) => fixture.startAddress.address + channel - 1,
  );
  return (
    <div className="setting-form">
      <SettingSection>
        <SettingRow label="fixture">
          <SettingText>{fixtureLabel(fixture, stage.fixtureTypes)}</SettingText>
        </SettingRow>
        {addresses.length > 0 ? (
          <SettingRow
            label="address"
            value={<SettingText figure>{numberSpan(addresses)}</SettingText>}
          />
        ) : null}
      </SettingSection>
      <InGroupsBlock groups={groupsHolding(groups, groupsOnStages, stage, capability)} />
    </div>
  );
}
