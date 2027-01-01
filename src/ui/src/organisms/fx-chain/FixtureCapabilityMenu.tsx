import { TypeSymbol } from '../../atoms/TypeSymbol';
import { ContextMenu } from '../../molecules/ContextMenu';
import {
  capabilityInstanceLabel,
  capabilityNumber,
  fixtureLabel,
  fixtureTypeOf,
} from '../../show/fixtureDisplay';
import { useUiStore } from '../../state/uiStore';
import { useStageFixtures } from '../../state/useShowViews';
import { explainedCapabilities } from './explainedCapabilities';

/** The capabilities of a fixture; picking one shows its FX Chain. */
export function FixtureCapabilityMenu({
  x,
  y,
  fixtureId,
  onClose,
}: {
  x: number;
  y: number;
  fixtureId: string;
  onClose: () => void;
}) {
  const { fixtures, fixtureTypes } = useStageFixtures();
  const selectFixture = useUiStore((s) => s.selectFixture);
  const fixture = fixtures.find((item) => item.id === fixtureId);
  const fixtureType = fixture && fixtureTypeOf(fixtureTypes, fixture);
  if (!fixture || !fixtureType) return null;
  const { mixed, channels } = explainedCapabilities(fixture, fixtureType);
  return (
    <ContextMenu
      x={x}
      y={y}
      heading={fixtureLabel(fixture, [fixtureType])}
      onClose={onClose}
      items={[...mixed, ...channels].map(({ capability, kind }, index) => {
        const number = capabilityNumber({ fixture, fixtureType, capability });
        const label = capabilityInstanceLabel(fixtureType, capability);
        return {
          // The number is only needed for a cell.
          label: number === String(fixture.number) ? label : `${number} ${label}`,
          icon: kind ? <TypeSymbol type={kind} /> : null,
          startsPart: index === mixed.length,
          onSelect: () => selectFixture(fixture.id, capability.id),
        };
      })}
    />
  );
}
