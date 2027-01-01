import { SettingRow } from '../../atoms/SettingRow';
import { SettingText } from '../../atoms/SettingText';
import { SettingSection } from '../../molecules/SettingSection';
import type { AxisDegrees, AxisLengths, FixtureType } from '../../protocol/wireTypes';
import { channelCountOf } from '../../show/fixtureParts';
import { findTypeNode, type TypeNode } from '../../show/typeTree';
import { useSourceFile } from '../../state/useShowViews';
import { CapabilityFields } from './CapabilityFields';
import { DefaultsTable } from './DefaultsTable';
import { SourceRows } from './FixtureTypeInspectorBody';

const AXES = ['x', 'y', 'z'] as const;

/** `x 0.00 · y 0.10 · z 0.00` */
function axisFigure(values: AxisLengths | AxisDegrees, print: (value: number) => string): string {
  return AXES.map((axis) => `${axis} ${print(values[axis])}`).join(' · ');
}

/** A library type, or what is selected inside it, as text. */
export function LibraryFixtureTypeRows({
  fixtureType,
  inside,
}: {
  fixtureType: FixtureType;
  inside: TypeNode | null;
}) {
  const found = inside && findTypeNode(fixtureType, inside);
  const filePresent = useSourceFile(fixtureType)?.present ?? false;
  if (!inside) {
    return (
      <>
        <SettingSection>
          {fixtureType.manufacturer ? (
            <SettingRow label="manufacturer">
              <SettingText>{fixtureType.manufacturer}</SettingText>
            </SettingRow>
          ) : null}
          <SourceRows fixtureType={fixtureType} filePresent={filePresent} />
          <SettingRow
            label="channels"
            title="The DMX addresses a fixture of this type listens on"
            value={<SettingText figure>{channelCountOf(fixtureType)}</SettingText>}
          />
        </SettingSection>
        <DefaultsTable fixtureType={fixtureType} readOnly />
      </>
    );
  }
  switch (found?.kind) {
    case undefined:
      return null;
    case 'part': {
      const { part } = found;
      return (
        <SettingSection>
          <SettingRow
            label="offset"
            title="From the center of its parent to its own center (m)"
            stacked
          >
            <SettingText figure>
              {axisFigure(part.offset, (meters) => meters.toFixed(2))}
            </SettingText>
          </SettingRow>
          <SettingRow
            label="rotation"
            title="Against its parent, at rest, in degrees around the fixture's own axes"
            stacked
          >
            <SettingText figure>
              {axisFigure(part.rotation, (degrees) => `${Math.round(degrees)}°`)}
            </SettingText>
          </SettingRow>
        </SettingSection>
      );
    }
    case 'capability':
      return <CapabilityFields fixtureType={fixtureType} capability={found.capability} readOnly />;
  }
}
