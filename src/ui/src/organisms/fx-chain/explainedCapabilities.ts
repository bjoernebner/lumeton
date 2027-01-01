import type { CapabilityInstance, Fixture, FixtureType } from '../../protocol/wireTypes';
import { capabilityInstanceKind, hasSeveralCells } from '../../show/fixtureDisplay';
import type { HeldBy } from '../../show/fixtureParts';

interface ExplainedCapability {
  capability: CapabilityInstance;
  kind: HeldBy | null;
}

/**
 * In the order of the menu. A fixture with several cells only offers Dim, Color and Motion, because a 5x5
 * matrix alone has 75 color channels.
 */
export function explainedCapabilities(
  fixture: Fixture,
  fixtureType: FixtureType,
): { mixed: ExplainedCapability[]; channels: ExplainedCapability[] } {
  const entries = fixture.capabilityInstances.map((capability) => ({
    capability,
    kind: capabilityInstanceKind(fixtureType, capability),
  }));
  return {
    mixed: entries.filter(({ kind }) => kind !== null && kind !== 'fixture'),
    channels: hasSeveralCells(fixtureType) ? [] : entries.filter(({ kind }) => kind === 'fixture'),
  };
}
